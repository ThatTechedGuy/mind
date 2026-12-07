//! What: a page (one note) as the list of notes shows it, and the id of a page.
//! Why: the sidebar needs the id and the title of each note, and not the text, thus a list of
//! many notes loads fast.
//! How: `PageId` holds a UUIDv7. These ids sort in the order that they were made, and two devices
//! do not make the same id, thus a later sync needs no change of ids.

use std::fmt;

use uuid::Uuid;

/// The id of a page. It does not change for the life of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub(crate) Uuid);

impl fmt::Display for PageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A page as the list of notes shows it: its id and its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub(crate) id: PageId,
    pub(crate) title: String,
}

impl Page {
    /// The id of the page.
    pub fn id(&self) -> PageId {
        self.id
    }

    /// The title of the page. It can be empty.
    pub fn title(&self) -> &str {
        &self.title
    }
}
