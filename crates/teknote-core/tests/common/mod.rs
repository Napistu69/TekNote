#![allow(dead_code)]
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use teknote_core::Vault;

pub struct Env {
    pub tmp: TempDir,
    pub root: PathBuf,
    pub local: PathBuf,
}

pub fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("MyVault");
    let local = tmp.path().join("local");
    Env { tmp, root, local }
}

impl Env {
    pub fn create(&self) -> Vault {
        Vault::create(&self.root, &self.local).unwrap()
    }
    pub fn open(&self) -> Vault {
        Vault::open(&self.root, &self.local).unwrap()
    }
    pub fn path(&self, rel: &str) -> PathBuf {
        teknote_core::util::from_rel(&self.root, rel)
    }
}

pub fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

/// Make sure a later write gets a different mtime on coarse filesystems.
pub fn tick() {
    std::thread::sleep(std::time::Duration::from_millis(20));
}
