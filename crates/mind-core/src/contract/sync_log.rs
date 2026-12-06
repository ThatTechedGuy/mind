//! The signatures of the sync protocol module: sync of the vault through the log in the bucket
//! (PRD Y1, Y3, Y4).

use crate::contract::paths::{PagePath, VaultPath};
use crate::contract::sync_store::SyncError;
use crate::contract::timestamp::Timestamp;

/// The changes that one sync operation made in the vault of this device.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct SyncedVaultChanges {
    changed_files: Vec<VaultPath>,
    removed_files: Vec<VaultPath>,
    conflict_copies: Vec<PagePath>,
}

impl SyncedVaultChanges {
    /// Makes the changes of one sync operation.
    pub fn new(
        changed_files: Vec<VaultPath>,
        removed_files: Vec<VaultPath>,
        conflict_copies: Vec<PagePath>,
    ) -> Self {
        Self {
            changed_files,
            removed_files,
            conflict_copies,
        }
    }

    /// Returns each file that is new or has new content from the other device.
    pub fn changed_files(&self) -> &[VaultPath] {
        &self.changed_files
    }

    /// Returns each file that the other device deleted or moved away.
    pub fn removed_files(&self) -> &[VaultPath] {
        &self.removed_files
    }

    /// Returns each second file that a failed merge made. The app shows a banner for it.
    pub fn conflict_copies(&self) -> &[PagePath] {
        &self.conflict_copies
    }
}

/// The state that the sync status indicator shows (PRD Y4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncStatus {
    /// The vault and the bucket are the same.
    Synced,
    /// A sync operation is in progress.
    Syncing,
    /// The device has no connection to the bucket.
    Offline,
    /// The last sync operation failed.
    Error,
}

impl SyncStatus {
    /// Returns the status after a sync operation with this result.
    pub fn after_sync(sync_result: &Result<SyncedVaultChanges, SyncError>) -> Self {
        match sync_result {
            Ok(_) => Self::Synced,
            Err(SyncError::Offline) => Self::Offline,
            Err(_) => Self::Error,
        }
    }
}

/// Makes the vault of this device and the bucket the same.
///
/// The functions wait for the network. Call them on a background thread.
///
/// Each implementation must keep this behaviour:
/// - It obeys the protocol of tech plan section 4.
/// - It writes each downloaded file through the write path. Thus a local change and a remote
///   change of one page merge, and a failed merge keeps the two files.
/// - A deletion from the other device moves the file to the Trash on the Mac.
/// - Two devices have the same vault after a crash, an incomplete upload, and a long time
///   offline.
pub trait VaultSync {
    /// Uploads the local changes and downloads the changes of the other device.
    ///
    /// The function downloads the text files. It downloads an attachment only when
    /// [`VaultSync::download_attachment`] asks for it.
    ///
    /// # Errors
    ///
    /// Returns an error if the device is offline, or if the bucket, the vault, or `state.db`
    /// fails. The next call continues the work.
    fn sync_vault(&mut self, time: Timestamp) -> Result<SyncedVaultChanges, SyncError>;

    /// Downloads one attachment of the `_assets` folder, when the user opens a page that
    /// shows it.
    ///
    /// # Errors
    ///
    /// Returns an error if the bucket has no such attachment, if the device is offline, or if
    /// the bucket or the vault fails.
    fn download_attachment(&mut self, attachment: &VaultPath) -> Result<(), SyncError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_after_a_sync_operation_follows_its_result() {
        assert_eq!(
            SyncStatus::after_sync(&Ok(SyncedVaultChanges::default())),
            SyncStatus::Synced
        );
        assert_eq!(
            SyncStatus::after_sync(&Err(SyncError::Offline)),
            SyncStatus::Offline
        );
        assert_eq!(
            SyncStatus::after_sync(&Err(SyncError::WrongKey)),
            SyncStatus::Error
        );
    }

    #[test]
    fn changes_keep_each_list_of_files() {
        let changed_file = VaultPath::new("Plan.md").unwrap();
        let removed_file = VaultPath::new("Old.md").unwrap();
        let conflict_copy = PagePath::new("Plan (conflict).md").unwrap();
        let changes = SyncedVaultChanges::new(
            vec![changed_file.clone()],
            vec![removed_file.clone()],
            vec![conflict_copy.clone()],
        );
        assert_eq!(changes.changed_files(), [changed_file]);
        assert_eq!(changes.removed_files(), [removed_file]);
        assert_eq!(changes.conflict_copies(), [conflict_copy]);
    }
}
