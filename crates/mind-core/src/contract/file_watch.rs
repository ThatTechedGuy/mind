//! The signatures of the file watch module: the changes that reach the vault folder (PRD S5).

use crate::contract::paths::VaultPath;

/// One change to a file or a folder of the vault.
///
/// A rename gives two events: the old path as removed, and the new path as changed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VaultFileEvent {
    /// The file is new, or it has new content.
    FileChanged(VaultPath),
    /// The file or the folder is not in the vault now.
    FileRemoved(VaultPath),
}

/// Watches the vault folder. Only the Mac has a watcher.
///
/// Each implementation must keep this behaviour:
/// - One change to one file gives one event, also when the file system reports it many times.
/// - It also reports the write operations of this process. The caller compares the file with
///   the text that it has.
pub trait VaultFileWatcher {
    /// Waits for the next event. Call it on a background thread.
    ///
    /// Returns `None` after the watch stops.
    fn wait_for_file_event(&mut self) -> Option<VaultFileEvent>;
}
