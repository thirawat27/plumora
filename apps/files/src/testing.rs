//! A folder that goes when a test is over.

use std::fs;
use std::path::PathBuf;

pub struct Disk(pub PathBuf);

impl Disk {
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-files-app-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}
