//! What: a page (one note) as the list of notes shows it, and the id of a page.
//! Why: the sidebar needs the id, the title, the icon, and the favourite state of each note, and
//! not the text, thus a list of many notes loads fast.
//! How: `PageId` holds a UUIDv7. These ids sort in the order that they were made, and two devices
//! do not make the same id, thus a later sync needs no change of ids.

use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use uuid::Uuid;

/// The id of a page. It does not change for the life of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub(crate) Uuid);

impl fmt::Display for PageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The facts about a page that the menu of a note shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageStats {
    pub(crate) edited: SystemTime,
    pub(crate) words: usize,
    pub(crate) characters: usize,
}

impl PageStats {
    /// The time that the page was last made or changed.
    pub fn edited(&self) -> SystemTime {
        self.edited
    }

    /// The count of the words of the text, without the title. Words are separated by spaces.
    pub fn words(&self) -> usize {
        self.words
    }

    /// The count of the characters of the text, without the title. Spaces count.
    pub fn characters(&self) -> usize {
        self.characters
    }
}

/// A page as the list of notes shows it: its id, its title, its icon, and if it is a favourite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub(crate) id: PageId,
    pub(crate) title: String,
    pub(crate) favourite: Option<SystemTime>,
    pub(crate) icon: Option<String>,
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

    /// Changes the title of this value, such as when the user renames the page in another
    /// view. It does not write to the database: `PagesService::rename` does that.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// The time that the page became a favourite, or `None` when it is not a favourite. The
    /// sidebar shows the favourites in the order of this time.
    pub fn favourite(&self) -> Option<SystemTime> {
        self.favourite
    }

    /// Changes the favourite state of this value, such as when the user adds the page to the
    /// favourites in a view. It does not write to the database: `PagesService::set_favourite`
    /// does that.
    pub fn set_favourite(&mut self, since: Option<SystemTime>) {
        self.favourite = since;
    }

    /// The icon of the page, such as an emoji. `None` means no icon: the apps show the page
    /// icon.
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    /// Changes the icon of this value, such as when the user picks an icon in another view. It
    /// does not write to the database: `PagesService::set_icon` does that.
    pub fn set_icon(&mut self, icon: Option<String>) {
        self.icon = icon;
    }

    /// The time that the page was made. A UUIDv7 holds the time that it was made, thus the
    /// database needs no column for it.
    pub fn created(&self) -> SystemTime {
        self.id.0.get_timestamp().map_or(UNIX_EPOCH, |time| {
            let (seconds, nanoseconds) = time.to_unix();
            UNIX_EPOCH + Duration::new(seconds, nanoseconds)
        })
    }
}
