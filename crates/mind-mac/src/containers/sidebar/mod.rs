//! What: This file is responsible for the state of the sidebar on the left of the window. The
//! state is the note of the active tab, the scroll position, the open rename, menu, and popover of a
//! row, and the drag of a page.
//! Why: as in Notion, the sidebar is where the user finds and makes the pages, and opens the
//! settings.
//! How: a view that shows the notes of the library as a tree under the "Private" header, and draws
//! again when the library changes. The library keeps the rows of the tree and the open pages, thus
//! all the windows show the same tree. When there are favourites, a "Favourites" section above the
//! "Private" header shows them, with the notes inside them. The view tells the main window which
//! note or screen to show with a `SidebarEvent`. While sync is on, the "Settings" row shows its icon.
//!
//! `render` draws the sidebar, `items` puts the two sections in one list, and `rows` draws the rows
//! of the list. `create` makes the new notes, `drag` moves a note or a favourite, `rename` renames a
//! note in its row, `row_menu` opens the menu of a row, and `rename_popover` opens the popover of
//! "Rename" in that menu.

mod create;
mod drag;
mod items;
mod rename;
mod rename_popover;
mod render;
mod row_menu;
mod rows;

use gpui_kit::{Context, Entity, EventEmitter, Subscription, UniformListScrollHandle};
use mind_core::{Page, PageId};

use crate::{
    components::sidebar_parts::RowIds,
    services::{
        library::{Library, Section},
        sync::Syncing,
    },
};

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
    /// Show the Library in the active tab, after a click on "Library".
    OpenLibrary,
}

impl Section {
    /// The element ids of the rows of the section.
    fn ids(self) -> &'static RowIds {
        match self {
            Self::Favourite(_) => &RowIds {
                row: "favourite-row",
                icon: "favourite-row-icon",
                chevron: "favourite-row-chevron",
                menu: "favourite-row-menu",
                add: "favourite-row-add",
            },
            Self::Private => &RowIds {
                row: "page-row",
                icon: "page-row-icon",
                chevron: "page-row-chevron",
                menu: "row-menu",
                add: "page-row-add",
            },
        }
    }
}

/// The sidebar.
pub struct Sidebar {
    /// The notes of the app. All the windows share it.
    library: Entity<Library>,
    /// The sync of the notes, for its icon.
    sync: Entity<Syncing>,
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
    /// The drag of a page, while it goes on.
    drag: Option<drag::PageDrag>,
    /// Draws the rows again when the library changes.
    _library: Subscription,
    /// Draws the icon again when the state of sync changes.
    _sync: Subscription,
}

impl Sidebar {
    /// Makes the sidebar of the notes in `library`, with the icon of their sync `sync`.
    pub fn new(library: Entity<Library>, sync: Entity<Syncing>, cx: &mut Context<Self>) -> Self {
        let observer = cx.observe(&library, |sidebar, library, cx| {
            // The row of the open menu or the rename can have gone: its note went to the
            // Trash or out of the favourites, or a page above it closed.
            let library = library.read(cx);
            let exists = |id: PageId, section: Section| library.row_of(id, section).is_some();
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
            _sync: cx.observe(&sync, |_, _, cx| cx.notify()),
            sync,
            open: None,
            scroll: UniformListScrollHandle::new(),
            rename: None,
            menu: None,
            popover: None,
            drag: None,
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
