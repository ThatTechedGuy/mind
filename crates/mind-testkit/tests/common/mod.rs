//! A temporary folder and a file reader that the tests of the generators share.

use std::fs;
use std::path::{Path, PathBuf};

/// A folder in the system temp folder.
///
/// The value deletes the folder when it drops.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Makes an empty folder.
    ///
    /// The folder name contains `name` and the process ID. Give each test a different `name`.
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
        // A folder that stays in the temp folder causes no problem. Thus the error has no use.
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Returns each file below `root` with its bytes, sorted by path.
///
/// The paths are relative to `root`.
pub fn read_all_files_sorted(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                files.push((path.strip_prefix(root).unwrap().to_path_buf(), bytes));
            }
        }
    }
    files.sort();
    files
}
