//! What: This file is responsible for the new notes that the sidebar makes. They are an empty
//! note from "Create page" or a `+` button, an empty database from the button next to the `+`, an
//! empty note inside another note from the `+` button of its row, and a copy of a note next to it
//! from "Duplicate" in its menu.
//! Why: the user must see the row of the new note, also when the list is longer than the window.
//! How: the sidebar asks the library for the note. The library adds it to the tree when the
//! database answers, opens the pages above it, and then calls the sidebar back, which scrolls the
//! list to its row. From a row of a favourite, the new note shows inside that favourite.

use gpui_kit::{App, Context};
use mind_core::{Page, PageId};

use super::{Section, Sidebar, SidebarEvent};

impl Sidebar {
    /// Makes a new note inside `parent`, or at the top level for `None`, then scrolls the list to
    /// its row in `section`.
    pub(super) fn create_page(
        &mut self,
        parent: Option<PageId>,
        section: Section,
        cx: &mut Context<Self>,
    ) {
        let then = self.scroll_to_new_row(section, cx);
        self.library
            .update(cx, |library, cx| library.create(parent, section, cx, then));
    }

    /// Makes a new database at the top level, scrolls the list to its row, and opens it. An empty note
    /// opens with a click, but the first step in a new database is always to look at its table.
    pub(super) fn create_database(&mut self, cx: &mut Context<Self>) {
        let scroll = self.scroll_to_new_row(Section::Private, cx);
        let sidebar = cx.entity().downgrade();
        self.library.update(cx, |library, cx| {
            library.create_database(None, Section::Private, cx, move |page, cx| {
                scroll(page.clone(), cx);
                let _ = sidebar.update(cx, |_, cx| cx.emit(SidebarEvent::Open(page)));
            });
        });
    }

    /// Makes a copy of the note `id`, then scrolls the list to its row in `section`.
    pub(super) fn duplicate_page(&mut self, id: PageId, section: Section, cx: &mut Context<Self>) {
        let then = self.scroll_to_new_row(section, cx);
        self.library
            .update(cx, |library, cx| library.duplicate(id, section, cx, then));
    }

    /// Returns the step after a new note is in the library: scroll the list to its row. The
    /// list moves only when the row is not on the screen.
    fn scroll_to_new_row(
        &self,
        section: Section,
        cx: &mut Context<Self>,
    ) -> impl FnOnce(Page, &mut App) + 'static {
        let sidebar = cx.entity().downgrade();
        move |page, cx| {
            let _ = sidebar.update(cx, |sidebar, cx| {
                // The library opened the pages above the new note, thus the note has a row. A
                // copy of a favourite is not a favourite, and has a row only under "Private".
                let library = sidebar.library.read(cx);
                if sidebar.scroll_to_row(page.id(), section, library)
                    || sidebar.scroll_to_row(page.id(), Section::Private, library)
                {
                    cx.notify();
                }
            });
        }
    }
}
