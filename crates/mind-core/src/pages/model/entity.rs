//! What: This file is responsible for a page (one note) as the list of notes shows it. It also
//! defines the id of a page.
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

// An app that keeps ids in its own types, such as the iPhone app, turns them into UUIDs and
// back.
impl From<Uuid> for PageId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<PageId> for Uuid {
    fn from(id: PageId) -> Self {
        id.0
    }
}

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

    /// The ids of the favourites among `pages`, in the order that the user added them: the
    /// order of the Favourites section. Two pages with the same time keep the order of their
    /// ids, thus each app shows the same order.
    pub fn favourite_order(pages: &[Page]) -> Vec<PageId> {
        Self::favourites(pages).into_iter().map(Page::id).collect()
    }

    /// The favourites of `pages`, in the order that the user added them.
    pub fn favourites(pages: &[Page]) -> Vec<&Page> {
        let mut favourites: Vec<&Page> = pages
            .iter()
            .filter(|page| page.favourite.is_some())
            .collect();
        favourites.sort_by_key(|page| (page.favourite, page.id));
        favourites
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use uuid::Uuid;

    use super::{Page, PageId};

    fn page(id: u128, favourite: Option<u64>) -> Page {
        Page {
            id: PageId(Uuid::from_u128(id)),
            title: String::new(),
            favourite: favourite.map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds)),
            icon: None,
        }
    }

    #[test]
    fn favourites_go_in_the_order_that_the_user_added_them() {
        // Page 1 was made first but became a favourite last. Page 4 is not a favourite.
        let pages = [
            page(1, Some(30)),
            page(2, Some(10)),
            page(3, Some(20)),
            page(4, None),
        ];
        let ids: Vec<u128> = Page::favourite_order(&pages)
            .iter()
            .map(|id| id.0.as_u128())
            .collect();
        assert_eq!(ids, [2, 3, 1]);
    }
}
