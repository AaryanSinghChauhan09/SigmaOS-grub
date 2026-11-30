//! SigmaOS GRUB bootloader configuration manager.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum GrubError {
    InvalidEntry(String),
}

impl fmt::Display for GrubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEntry(e) => write!(f, "invalid entry: {e}"),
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
        Self { default_entry: "0".to_string(), timeout: 5, entries: BTreeMap::new() }
    }

    pub fn add_entry(&mut self, entry: BootEntry) -> Result<(), GrubError> {
        if entry.title.is_empty() || entry.kernel.is_empty() {
            return Err(GrubError::InvalidEntry("title or kernel empty".into()));
        }
        self.entries.insert(entry.id.clone(), entry);
        Ok(())
    }

    pub fn list_entries(&self) -> Vec<&BootEntry> {
        self.entries.values().collect()
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_entry() {
        let mut cfg = GrubConfig::new();
        let entry = BootEntry { id: "1".to_string(), title: "SigmaOS".to_string(), kernel: "/vmlinuz".to_string(), initrd: "/initrd".to_string(), options: "rw".to_string() };
        assert!(cfg.add_entry(entry.clone()).is_ok());
        assert_eq!(cfg.list_entries().len(), 1);
    }

    #[test]
    fn test_json_roundtrip() {
        let mut cfg = GrubConfig::new();
        cfg.add_entry(BootEntry { id: "1".to_string(), title: "SigmaOS".to_string(), kernel: "/vmlinuz".to_string(), initrd: "/initrd".to_string(), options: "rw".to_string() }).unwrap();
        let json = cfg.to_json().unwrap();
        let cfg2 = GrubConfig::from_json(&json).unwrap();
        assert_eq!(cfg2.entries.len(), 1);
    }
}
