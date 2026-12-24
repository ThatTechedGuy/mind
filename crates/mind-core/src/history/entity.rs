//! What: This file is responsible for a version of a page, as the list of the versions shows it. It
//! also defines the id of a version.
//! Why: a list of versions must load fast, thus it has no text.
//! How: the version with no id is the page as it is now. Its text changes with each save, thus it has
//! nothing to restore.

use std::time::SystemTime;

use uuid::Uuid;

/// The id of an old version. It does not change for the life of the version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VersionId(pub(crate) Uuid);

// An app that keeps ids in its own types turns them into UUIDs and back.
impl From<Uuid> for VersionId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<VersionId> for Uuid {
    fn from(id: VersionId) -> Self {
        id.0
    }
}

/// A version of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageVersion {
    pub(crate) id: Option<VersionId>,
    pub(crate) edited: SystemTime,
    pub(crate) author: Option<String>,
}

impl PageVersion {
    /// The id of the version, or `None` for the page as it is now.
    pub fn id(&self) -> Option<VersionId> {
        self.id
    }

    /// The time of the last change in the version.
    pub fn edited(&self) -> SystemTime {
        self.edited
    }

    /// The name of the assistant that made the changes, such as "Claude Code". `None` is the user.
    pub fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }
}
