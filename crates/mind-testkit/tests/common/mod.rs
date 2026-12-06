//! Helpers for the tests of the generators.

use std::fs;
use std::path::{Path, PathBuf};

/// A folder in the system temp folder. It is deleted when the value is dropped.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Makes an empty folder with a name that is unique for this test and this process.
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("mind-testkit-{name}-{}", std::process::id()));
        if path.exists() {
            fs::remove_dir_all(&path).unwrap();
        }
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    /// Returns the path of the folder.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // A folder that stays in the temp folder does no harm.
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Returns each file below `root`, relative to `root`, with its bytes, in path order.
pub fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                out.push((path.strip_prefix(root).unwrap().to_path_buf(), bytes));
            }
        }
    }
    out.sort();
    out
}
