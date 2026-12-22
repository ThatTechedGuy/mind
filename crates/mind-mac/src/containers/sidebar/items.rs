//! What: This file is responsible for the items of the list in the sidebar. It gives the item at each
//! index, and the index of the row of a note.
//! Why: as in Notion, the favourites and the tree scroll together. One list for both draws only the
//! items on the screen, also when the favourites have thousands of rows.
//! How: the "Favourites" header, the rows of the favourites, the "Private" header, and the rows of
//! the tree are one after the other. All of them have one height, thus an index and a place on the
//! screen come from arithmetic. With no favourites, the list starts at the "Private" header.

use gpui_kit::ScrollStrategy;
use mind_core::PageId;

use super::{Section, Sidebar};
use crate::services::library::Library;

/// One item of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    FavouritesHeader,
    /// A row of the favourites, by its index in `Library::favourite_rows`.
    Favourite(usize),
    PrivateHeader,
    /// A row of the tree, by its index in `Library::rows`.
    Private(usize),
}

/// The items of the list, as the numbers of rows in the two sections.
#[derive(Debug, Clone, Copy)]
pub(super) struct Items {
    favourites: usize,
    private: usize,
}

impl Items {
    /// The items for the rows of `library`.
    pub(super) fn new(library: &Library) -> Self {
        Self {
            favourites: library.favourite_rows().rows().len(),
            private: library.rows().len(),
        }
    }

    /// The number of items.
    pub(super) fn count(self) -> usize {
        self.first_private() + self.private
    }

    /// The index of the first row of the favourites.
    pub(super) const FIRST_FAVOURITE: usize = 1;

    /// The index of the "Private" header.
    pub(super) fn private_header(self) -> usize {
        match self.favourites {
            0 => 0,
            rows => Self::FIRST_FAVOURITE + rows,
        }
    }

    /// The index of the first row of the tree.
    pub(super) fn first_private(self) -> usize {
        self.private_header() + 1
    }

    /// The item at `index`.
    pub(super) fn at(self, index: usize) -> Item {
        let header = self.private_header();
        if index > header {
            Item::Private(index - self.first_private())
        } else if index == header {
            Item::PrivateHeader
        } else if index < Self::FIRST_FAVOURITE {
            Item::FavouritesHeader
        } else {
            Item::Favourite(index - Self::FIRST_FAVOURITE)
        }
    }
}

impl Sidebar {
    /// Scrolls the list to the row of the note `id` in `section`, when it is not on the screen.
    /// Returns false when the section does not show the note.
    pub(super) fn scroll_to_row(&self, id: PageId, section: Section, library: &Library) -> bool {
        let Some(row) = library.row_of(id, section) else {
            return false;
        };
        let first = match section {
            Section::Favourite(_) => Items::FIRST_FAVOURITE,
            Section::Private => Items::new(library).first_private(),
        };
        self.scroll
            .scroll_to_item(first + row, ScrollStrategy::Nearest);
        true
    }
}
