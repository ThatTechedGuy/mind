//! What: This file is responsible for the state of the sidebar on the left of the window. The
//! state is the note of the active tab, the scroll position, and the open rename, menu, and
//! popover of a row.
//! Why: as in Notion, the sidebar is where the user finds and makes the pages, and opens the
//! settings.
//! How: a view that shows one row for each of the 25 newest notes in the library, and draws
//! again when the library changes. A "View all" row under them opens the Library, which shows
//! all the notes. When there are favourites, a "Favourites" section above the "Private"
//! header shows one more row for each of them. These rows look and act as the rows of the
//! list. The view tells the main window which note or screen to show with a `SidebarEvent`.
//!
//! `render` draws the sidebar and `rows` its rows. `create` makes the new notes, `rename` renames
//! a note in its row, `row_menu` opens the menu of a row, and `rename_popover` opens the popover
//! of "Rename" in that menu.

mod create;
mod rename;
mod rename_popover;
mod render;
mod row_menu;
mod rows;

use std::ops::Range;

use gpui_kit::{Context, Entity, EventEmitter, Subscription, UniformListScrollHandle};
use mind_core::{Page, PageId};

use crate::services::library::Library;

/// The most notes that the list shows: the newest ones. "View all" under them opens the
/// Library, which shows all the notes.
const SHOWN_NOTES: usize = 25;

/// The indexes in the library of the notes that the list shows, when the library has `count`
/// notes. The list shows the newest notes, oldest first, thus a new note is always in it.
fn shown(count: usize) -> Range<usize> {
    count.saturating_sub(SHOWN_NOTES)..count
}

/// What the sidebar asks the main window to do.
#[derive(Debug, Clone)]
pub enum SidebarEvent {
    /// Open the search window, after a click on the "Search" row.
    Search,
    /// Show the note in the active tab, after a click on its row.
    Open(Page),
    /// Show the note in a new tab, from the menu of its row.
    OpenInNewTab(Page),
    /// Show the note in a new window, from the menu of its row.
    OpenInNewWindow(Page),
    /// Show the note in the side peek, from the menu of its row.
    OpenInSidePeek(Page),
    /// Show the Library in the active tab, after a click on "View all".
    OpenLibrary,
}

/// A list of rows in the sidebar. A favourite note has a row in each list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// The rows under the "Favourites" header.
    Favourites,
    /// The rows under the "Private" header: all the notes.
    Private,
}

impl Section {
    /// The element ids of a row and of its `…` button. The tests find the rows by them.
    fn ids(self) -> (&'static str, &'static str) {
        match self {
            Self::Favourites => ("favourite-row", "favourite-row-menu"),
            Self::Private => ("page-row", "row-menu"),
        }
    }
}

/// The sidebar.
pub struct Sidebar {
    /// The notes of the app. All the windows share it.
    library: Entity<Library>,
    /// The note of the active tab. Its row has the selected colour.
    open: Option<PageId>,
    /// The scroll position of the list. The list and its scrollbar share it.
    scroll: UniformListScrollHandle,
    /// The row that the user renames now, if any.
    rename: Option<rename::Rename>,
    /// The open menu of a row, if any.
    menu: Option<row_menu::RowMenu>,
    /// The open rename popover of a row, if any.
    popover: Option<rename_popover::RowRenamePopover>,
    /// Draws the rows again when the library changes.
    _library: Subscription,
}

impl Sidebar {
    /// Makes the sidebar of the notes in `library`.
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        let observer = cx.observe(&library, |sidebar, library, cx| {
            // The row of the open menu or the rename can have gone: its note went to the
            // Trash, or out of the favourites.
            let library = library.read(cx);
            let exists = |id: PageId, section: Section| match section {
                Section::Favourites => library.favourites().any(|page| page.id() == id),
                Section::Private => library.pages().iter().any(|page| page.id() == id),
            };
            if sidebar
                .rename
                .as_ref()
                .is_some_and(|rename| !exists(rename.id, rename.section))
            {
                sidebar.rename = None;
            }
            if sidebar
                .menu
                .as_ref()
                .is_some_and(|menu| !exists(menu.key.0, menu.key.1))
            {
                sidebar.menu = None;
            }
            if sidebar
                .popover
                .as_ref()
                .is_some_and(|popover| !exists(popover.key.0, popover.key.1))
            {
                sidebar.popover = None;
            }
            cx.notify();
        });
        Self {
            library,
            open: None,
            scroll: UniformListScrollHandle::new(),
            rename: None,
            menu: None,
            popover: None,
            _library: observer,
        }
    }

    /// Gives the row of the note `id` the selected colour, and takes it from the other rows.
    pub fn select(&mut self, id: Option<PageId>, cx: &mut Context<Self>) {
        self.open = id;
        cx.notify();
    }
}

// Lets the main window listen for `SidebarEvent`.
impl EventEmitter<SidebarEvent> for Sidebar {}
