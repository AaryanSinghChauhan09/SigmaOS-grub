//! SigmaOS GRUB bootloader configuration manager.
//!
//! Manages GRUB configuration, kernel entries, and boot parameters.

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
}

impl Default for GrubConfig {
    fn default() -> Self {
        Self::new()
    }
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
}
