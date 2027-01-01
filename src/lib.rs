// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS GRUB bootloader configuration manager.
//!
//! Manages GRUB configuration, kernel entries, and boot parameters.
//! Supports JSON-backed state, `grub.cfg` rendering, and a limited
//! `grub.cfg` parser for reading existing bootloader configs.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum GrubError {
    InvalidEntry(String),
    ConfigNotFound,
    UpdateFailed(String),
}

impl fmt::Display for GrubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEntry(e) => write!(f, "invalid entry: {e}"),
            Self::ConfigNotFound => write!(f, "config not found"),
            Self::UpdateFailed(e) => write!(f, "update failed: {e}"),
        }
    }
}

impl std::error::Error for GrubError {}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BootEntry {
    pub id: String,
    pub title: String,
    pub kernel: String,
    pub initrd: String,
    pub options: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GrubConfig {
    pub default_entry: String,
    pub timeout: u32,
    pub entries: BTreeMap<String, BootEntry>,
}

impl GrubConfig {
    pub fn new() -> Self {
        Self {
            default_entry: "0".to_string(),
            timeout: 5,
            entries: BTreeMap::new(),
        }
    }

    pub fn add_entry(&mut self, entry: BootEntry) -> Result<(), GrubError> {
        if entry.title.is_empty() || entry.kernel.is_empty() {
            return Err(GrubError::InvalidEntry("title or kernel empty".into()));
        }
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    pub fn get_entry(&self, id: &str) -> Option<&BootEntry> {
        self.entries.get(id)
    }

    pub fn list_entries(&self) -> Vec<&BootEntry> {
        self.entries.values().collect()
    }

    pub fn set_default(&mut self, id: &str) -> Result<(), GrubError> {
        if !self.entries.contains_key(id) {
            return Err(GrubError::InvalidEntry(format!("entry {id} not found")));
        }
        self.default_entry = id.to_string();
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Render the configuration as a GRUB2 `grub.cfg` document with one
    /// `menuentry` block per entry, `set default`/`set timeout` header,
    /// and `--id` hints matching the entry ids.
    pub fn to_grub_cfg(&self) -> String {
        let mut out = String::new();
        // GRUB's `default` is the menu index of the saved entry.
        let default_idx = self
            .entries
            .keys()
            .position(|k| k == &self.default_entry)
            .unwrap_or(0);
        out.push_str(&format!("set default=\"{default_idx}\"\n"));
        out.push_str(&format!("set timeout={}\n\n", self.timeout));
        for entry in self.entries.values() {
            out.push_str(&format!(
                "menuentry '{}' --id '{}' {{\n",
                entry.title.replace('\'', "'\\''"),
                entry.id
            ));
            out.push_str(&format!("    linux {} {}\n", entry.kernel, entry.options));
            out.push_str(&format!("    initrd {}\n", entry.initrd));
            out.push_str("}\n\n");
        }
        out
    }
}

impl Default for GrubConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a `grub.cfg` text file into a [`GrubConfig`].
///
/// The parser handles the subset of GRUB2 syntax that SigmaOS emits:
///
/// * `set default="N"` or `set default=N`
/// * `set timeout=N`
/// * `menuentry 'title' --id 'id' { linux /path options\n  initrd /path\n }`
///
/// Unknown directives are silently skipped.  The function never fails; entries
/// that cannot be fully parsed (missing `linux` or `initrd` lines) are
/// omitted from the result.
pub fn parse_grub_cfg(text: &str) -> GrubConfig {
    let mut cfg = GrubConfig::new();
    let mut lines = text.lines().peekable();

    while let Some(raw) = lines.next() {
        let line = raw.trim();

        // set default="N" or set default=N
        if let Some(rest) = line.strip_prefix("set default=") {
            let v = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            cfg.default_entry = v;
            continue;
        }

        // set timeout=N
        if let Some(rest) = line.strip_prefix("set timeout=") {
            if let Ok(n) = rest.trim().parse::<u32>() {
                cfg.timeout = n;
            }
            continue;
        }

        // menuentry 'title' [--id 'id'] {
        if line.starts_with("menuentry ") {
            // Extract quoted title (single or double quotes).
            let (title, rest_after_title) = extract_quoted(line.trim_start_matches("menuentry "));

            // Extract optional --id 'id'.
            let mut id: Option<String> = None;
            let mut search = rest_after_title;
            while !search.is_empty() {
                let s = search.trim_start();
                if let Some(rest_id) = s.strip_prefix("--id") {
                    let (val, rest2) = extract_quoted(rest_id.trim_start());
                    if !val.is_empty() {
                        id = Some(val);
                        search = rest2;
                        continue;
                    }
                }
                break;
            }

            // The entry id defaults to the title if --id is absent.
            let entry_id = id.unwrap_or_else(|| {
                title
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect()
            });

            // Accumulate lines inside `{…}`.
            //
            // GRUB2 allows the opening brace on the same line as `menuentry`
            // (most common) or on its own next line.  The outer loop already
            // consumed the `menuentry` line, so `depth` starts at 1 (we know
            // we're inside a block).  A standalone `{` must NOT increment
            // `depth` — it's the opening brace of the block we already
            // accounted for.  Only truly nested `{` blocks (rare in practice)
            // should increment depth.
            let mut kernel = String::new();
            let mut initrd = String::new();
            let mut options = String::new();
            let mut depth = 1u32;
            // Track whether we've seen the opening brace yet; the first
            // standalone `{` is the block-open, not a nested block.
            let mut seen_open_brace = false;

            for inner_raw in lines.by_ref() {
                let inner = inner_raw.trim();
                if inner == "{" {
                    if !seen_open_brace {
                        // This is the block-opening brace on its own line;
                        // depth is already 1, so just mark it seen.
                        seen_open_brace = true;
                    } else {
                        // Genuinely nested block — increment depth.
                        depth += 1;
                    }
                    continue;
                }
                seen_open_brace = true; // any non-{ line means we're inside
                if inner == "}" {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    continue;
                }
                // linux /path/to/vmlinuz options…
                if let Some(rest) = inner.strip_prefix("linux ") {
                    let mut parts = rest.splitn(2, char::is_whitespace);
                    kernel = parts.next().unwrap_or("").to_string();
                    options = parts.next().unwrap_or("").trim().to_string();
                    continue;
                }
                // initrd /path/to/initrd
                if let Some(rest) = inner.strip_prefix("initrd ") {
                    initrd = rest.trim().to_string();
                    continue;
                }
            }

            // Only record the entry if we found a kernel path.
            if !kernel.is_empty() && !title.is_empty() {
                let entry = BootEntry {
                    id: entry_id,
                    title,
                    kernel,
                    initrd,
                    options,
                };
                // Ignore add_entry errors (duplicate ids, etc.)
                let _ = cfg.add_entry(entry);
            }
        }
    }

    cfg
}

/// Extract a single-or-double-quoted string from the start of `s`.
///
/// Returns `(value, rest_after_closing_quote)`.  If `s` does not start with
/// a quote character, returns `(first_word, rest)` using whitespace as the
/// delimiter.
fn extract_quoted(s: &str) -> (String, &str) {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('\'') {
        if let Some(end) = rest.find('\'') {
            return (rest[..end].to_string(), &rest[end + 1..]);
        }
    }
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_string(), &rest[end + 1..]);
        }
    }
    // No quotes — take the first whitespace-delimited word.
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    (s[..end].to_string(), &s[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_entry() {
        let mut cfg = GrubConfig::new();
        let entry = BootEntry {
            id: "1".to_string(),
            title: "SigmaOS".to_string(),
            kernel: "/vmlinuz-linux".to_string(),
            initrd: "/initramfs-linux.img".to_string(),
            options: "rw quiet".to_string(),
        };
        assert!(cfg.add_entry(entry.clone()).is_ok());
        assert_eq!(cfg.get_entry("1").unwrap().title, "SigmaOS");
    }

    #[test]
    fn test_set_default() {
        let mut cfg = GrubConfig::new();
        let entry = BootEntry {
            id: "1".to_string(),
            title: "SigmaOS".to_string(),
            kernel: "/vmlinuz-linux".to_string(),
            initrd: "/initramfs-linux.img".to_string(),
            options: "rw quiet".to_string(),
        };
        cfg.add_entry(entry).unwrap();
        assert!(cfg.set_default("1").is_ok());
        assert_eq!(cfg.default_entry, "1");
    }

    #[test]
    fn test_invalid_entry() {
        let mut cfg = GrubConfig::new();
        let entry = BootEntry {
            id: "1".to_string(),
            title: "".to_string(),
            kernel: "/vmlinuz-linux".to_string(),
            initrd: "/initramfs-linux.img".to_string(),
            options: "rw quiet".to_string(),
        };
        assert!(cfg.add_entry(entry).is_err());
    }

    #[test]
    fn test_json_roundtrip() {
        let mut cfg = GrubConfig::new();
        let entry = BootEntry {
            id: "1".to_string(),
            title: "SigmaOS".to_string(),
            kernel: "/vmlinuz-linux".to_string(),
            initrd: "/initramfs-linux.img".to_string(),
            options: "rw quiet".to_string(),
        };
        cfg.add_entry(entry).unwrap();
        let json = cfg.to_json().unwrap();
        let cfg2 = GrubConfig::from_json(&json).unwrap();
        assert_eq!(cfg2.entries.len(), 1);
    }

    #[test]
    fn test_list_entries() {
        let mut cfg = GrubConfig::new();
        cfg.add_entry(BootEntry {
            id: "1".to_string(),
            title: "SigmaOS".to_string(),
            kernel: "/vmlinuz-linux".to_string(),
            initrd: "/initramfs-linux.img".to_string(),
            options: "rw quiet".to_string(),
        })
        .unwrap();
        let list = cfg.list_entries();
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_to_grub_cfg() {
        // Arrange
        let mut cfg = GrubConfig::new();
        cfg.timeout = 10;
        for (id, title) in [("1", "SigmaOS"), ("2", "Rescue")] {
            cfg.add_entry(BootEntry {
                id: id.to_string(),
                title: title.to_string(),
                kernel: format!("/boot/vmlinuz-{id}"),
                initrd: format!("/boot/initrd-{id}.img"),
                options: "rw quiet".to_string(),
            })
            .unwrap();
        }
        cfg.set_default("2").unwrap();
        // Act
        let text = cfg.to_grub_cfg();
        // Assert
        assert!(text.contains("set default=\"1\""));
        assert!(text.contains("set timeout=10"));
        assert!(text.contains("menuentry 'SigmaOS' --id '1' {"));
        assert!(text.contains("    linux /boot/vmlinuz-1 rw quiet"));
        assert!(text.contains("    initrd /boot/initrd-1.img"));
        assert!(text.contains("menuentry 'Rescue' --id '2' {"));
    }

    #[test]
    fn test_parse_grub_cfg_roundtrip_aaa() {
        // Arrange: build a config, render to grub.cfg, parse back
        let mut orig = GrubConfig::new();
        orig.timeout = 15;
        orig.add_entry(BootEntry {
            id: "sigmaos".to_string(),
            title: "SigmaOS Linux".to_string(),
            kernel: "/boot/vmlinuz-linux".to_string(),
            initrd: "/boot/initramfs-linux.img".to_string(),
            options: "root=/dev/nvme0n1p3 rw quiet".to_string(),
        })
        .unwrap();
        orig.add_entry(BootEntry {
            id: "rescue".to_string(),
            title: "Rescue Shell".to_string(),
            kernel: "/boot/vmlinuz-linux".to_string(),
            initrd: "/boot/initramfs-linux-fallback.img".to_string(),
            options: "root=/dev/nvme0n1p3 rw single".to_string(),
        })
        .unwrap();
        orig.set_default("rescue").unwrap();
        // Act: render then parse
        let text = orig.to_grub_cfg();
        let parsed = parse_grub_cfg(&text);
        // Assert
        assert_eq!(parsed.timeout, 15);
        assert_eq!(parsed.entries.len(), 2);
        let e = parsed.get_entry("sigmaos").unwrap();
        assert_eq!(e.title, "SigmaOS Linux");
        assert_eq!(e.kernel, "/boot/vmlinuz-linux");
        assert!(e.options.contains("root=/dev/nvme0n1p3"));
        let r = parsed.get_entry("rescue").unwrap();
        assert_eq!(r.initrd, "/boot/initramfs-linux-fallback.img");
    }

    #[test]
    fn test_parse_grub_cfg_skips_unknown_directives_aaa() {
        // Arrange: real-world-ish grub.cfg with extra directives
        let text = "\
insmod part_gpt
insmod ext2
set default=\"0\"
set timeout=5

menuentry 'SigmaOS' --id 'sigmaos' {
    search --no-floppy --label --set=root 'sigmaos'
    linux /boot/vmlinuz root=LABEL=sigmaos rw
    initrd /boot/initramfs.img
}
";
        // Act
        let cfg = parse_grub_cfg(text);
        // Assert
        assert_eq!(cfg.timeout, 5);
        assert_eq!(cfg.entries.len(), 1);
        let e = cfg.get_entry("sigmaos").unwrap();
        assert_eq!(e.kernel, "/boot/vmlinuz");
        assert!(e.options.contains("root=LABEL=sigmaos"));
    }

    #[test]
    fn test_parse_grub_cfg_empty_aaa() {
        // Arrange
        let cfg = parse_grub_cfg("# just a comment\n");
        // Assert: defaults
        assert_eq!(cfg.timeout, 5);
        assert!(cfg.entries.is_empty());
    }

    #[test]
    fn test_parse_grub_cfg_no_id_uses_title_slug_aaa() {
        // Arrange: menuentry without --id
        let text = "\
set default=0
set timeout=3
menuentry 'My OS' {
    linux /vmlinuz rw
    initrd /initrd.img
}
";
        // Act
        let cfg = parse_grub_cfg(text);
        // Assert: id is a slugified version of the title
        assert_eq!(cfg.entries.len(), 1);
        let key = cfg.entries.keys().next().unwrap();
        assert_eq!(key, "my-os");
    }

    #[test]
    fn test_parse_grub_cfg_brace_on_own_line_aaa() {
        // Arrange: brace on its own line (valid but uncommon GRUB2 style).
        // Before the fix this inflated depth to 2 and the block never closed,
        // losing the entry entirely.
        let text = "\
set default=0
set timeout=5
menuentry 'Debian GNU/Linux' --id 'debian'
{
    linux /vmlinuz root=/dev/sda1 ro quiet
    initrd /initrd.img
}
";
        // Act
        let cfg = parse_grub_cfg(text);
        // Assert — entry must be parsed correctly
        assert_eq!(cfg.entries.len(), 1);
        let e = cfg.entries.get("debian").expect("entry 'debian' not found");
        assert_eq!(e.title, "Debian GNU/Linux");
        assert_eq!(e.kernel, "/vmlinuz");
        assert!(e.options.contains("root=/dev/sda1"));
        assert_eq!(e.initrd, "/initrd.img");
    }
}
