//! What: This file is responsible for the id of a file of a page, such as a picture. The file is an
//! asset.
//! Why: a picture block holds only the id of its file, thus its kind stays a small `Copy` value,
//! and the database keeps the bytes of the file in its own table (decision 4 of Slice 4).
//! How: one UUIDv7, as the id of a block. The database makes the id when it saves the file.

use uuid::Uuid;

/// The id of a file of a page, such as a picture. It does not change for the life of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetId(Uuid);

impl Default for AssetId {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetId {
    /// Makes the id of a new file.
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }

    /// Makes an asset id from the UUID that the database keeps.
    pub fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// The UUID of the file, for the database.
    pub fn uuid(self) -> Uuid {
        self.0
    }
}
