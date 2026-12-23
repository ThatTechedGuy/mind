//! What: This file is responsible for a page (one note) as the list of notes shows it. It also
//! defines the id of a page, and the place of a page in the tree.
//! Why: the sidebar needs the id, the title, the icon, and the favourite state of each note, and
//! not the text, thus a list of many notes loads fast.
//! How: `PageId` holds a UUIDv7. These ids sort in the order that they were made, and two devices
//! do not make the same id, thus a later sync needs no change of ids.

use std::{
    fmt,
    str::FromStr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use uuid::Uuid;

use crate::databases::Change;

/// The id of a page. It does not change for the life of the page.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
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

// An app that keeps the id of a page in a text file reads it back with this.
impl FromStr for PageId {
    type Err = uuid::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(text).map(Self)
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

/// The place of a page in the favourites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Favourite {
    /// The time that the page became a favourite.
    pub(crate) since: SystemTime,
    /// The order key of the page in the favourites.
    pub(crate) key: String,
}

/// The place of a page in the tree, as the database keeps it. `PageTree::places_after_drop` gives
/// the new places of a move, and `PageTree::set_places` gives the old ones back, for Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePlace {
    /// The page.
    pub(crate) id: PageId,
    /// The page that it is inside, or `None` for the top level.
    pub(crate) parent: Option<PageId>,
    /// Its order key among the pages of the same parent.
    pub(crate) tree_key: String,
}

/// A copy of a page, with all that an app must show in place of a new load.
#[derive(Debug, Clone, PartialEq)]
pub struct PageCopy {
    /// The copy.
    pub page: Page,
    /// The copies of the rows, when the page is a database.
    pub rows: Vec<Page>,
    /// The new places of the pages after the copy, when they moved to make room.
    pub moved: Vec<PagePlace>,
    /// The values of the copy, when the page is a row, as changes to the content of its database. They
    /// are in the file already.
    pub values: Vec<Change>,
}

impl From<Page> for PageCopy {
    /// A new page, which has only itself.
    fn from(page: Page) -> Self {
        Self {
            page,
            rows: Vec::new(),
            moved: Vec::new(),
            values: Vec::new(),
        }
    }
}

/// The order key of a favourite, as the database keeps it. `PageTree::favourites_after_drop` gives
/// the new keys of a move, and `PageTree::set_favourite_places` gives the old ones back, for Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavouritePlace {
    /// The page.
    pub(crate) id: PageId,
    /// Its order key among the favourites.
    pub(crate) key: String,
}

/// A page as the list of notes shows it: its id, its title, its icon, its place in the tree, and
/// if it is a favourite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub(crate) id: PageId,
    pub(crate) title: String,
    pub(crate) icon: Option<String>,
    pub(crate) favourite: Option<Favourite>,
    /// The page that this page is inside, as the database has it. That page can be in the Trash,
    /// thus an app asks `PageTree::parent`. `None` is the top level.
    pub(crate) parent: Option<PageId>,
    /// The order key of the page among the pages of the same parent.
    pub(crate) tree_key: String,
    /// Whether the page is a database: the pages inside it are its rows.
    pub(crate) is_database: bool,
}

impl Page {
    /// The id of the page.
    pub fn id(&self) -> PageId {
        self.id
    }

    /// Whether the page is a database. Then the pages inside it are its rows, and the sidebar does
    /// not show them.
    pub fn is_database(&self) -> bool {
        self.is_database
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

    /// The time that the page became a favourite, or `None` when it is not a favourite.
    pub fn favourite(&self) -> Option<SystemTime> {
        self.favourite.as_ref().map(|favourite| favourite.since)
    }

    /// The place of the page among the pages of the same parent. Two pages can have the same key,
    /// such as a page of the top level and a page that is there because its parent is in the
    /// Trash. Then the older page comes first.
    pub(crate) fn place(&self) -> (&str, PageId) {
        (&self.tree_key, self.id)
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

    /// The ids of the favourites among `pages`, in the order of their keys: the order of the
    /// Favourites section. Two pages with the same key keep the order of their ids, thus each app
    /// shows the same order.
    pub fn favourite_order(pages: &[Page]) -> Vec<PageId> {
        Self::favourites(pages).into_iter().map(Page::id).collect()
    }

    /// The favourites of `pages`, in the order of their keys. A new favourite goes at the end.
    pub fn favourites(pages: &[Page]) -> Vec<&Page> {
        let mut favourites: Vec<(&str, &Page)> = pages
            .iter()
            .filter_map(|page| Some((page.favourite.as_ref()?.key.as_str(), page)))
            .collect();
        favourites.sort_by_key(|(key, page)| (*key, page.id));
        favourites.into_iter().map(|(_, page)| page).collect()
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
    use std::time::UNIX_EPOCH;

    use uuid::Uuid;

    use super::{Favourite, Page, PageId};

    fn page(id: u128, favourite: Option<&str>) -> Page {
        Page {
            id: PageId(Uuid::from_u128(id)),
            title: String::new(),
            icon: None,
            favourite: favourite.map(|key| Favourite {
                since: UNIX_EPOCH,
                key: key.to_owned(),
            }),
            parent: None,
            tree_key: String::new(),
            is_database: false,
        }
    }

    #[test]
    fn favourites_go_in_the_order_of_their_keys() {
        // Page 1 was made first but is the last favourite. Page 4 is not a favourite.
        let pages = [
            page(1, Some("00000003")),
            page(2, Some("00000001")),
            page(3, Some("000000018")),
            page(4, None),
        ];
        let ids: Vec<u128> = Page::favourite_order(&pages)
            .iter()
            .map(|id| id.0.as_u128())
            .collect();
        assert_eq!(ids, [2, 3, 1]);
    }
}
