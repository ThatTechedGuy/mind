//! What: This file is responsible for the new notes that the sidebar makes. They are an empty
//! note from "Create page" or a `+` button, an empty note inside another note from the `+` button
//! of its row, and a copy of a note next to it from "Duplicate" in its menu.
//! Why: the user must see the row of the new note, also when the list is longer than the window.
//! How: the sidebar asks the library for the note. The library adds it to the tree when the
//! database answers, opens the pages above it, and then calls the sidebar back, which scrolls the
//! list to its row.

use gpui_kit::{App, Context, ScrollStrategy};
use mind_core::{Page, PageId};

use super::Sidebar;

impl Sidebar {
    /// Makes a new note inside `parent`, or at the top level for `None`, then scrolls the list to
    /// its row.
    pub(super) fn create_page(&mut self, parent: Option<PageId>, cx: &mut Context<Self>) {
        let then = self.scroll_to_new_row(cx);
        self.library
            .update(cx, |library, cx| library.create(parent, cx, then));
    }

    /// Makes a copy of the note `id`, then scrolls the list to its row.
    pub(super) fn duplicate_page(&mut self, id: PageId, cx: &mut Context<Self>) {
        let then = self.scroll_to_new_row(cx);
        self.library
            .update(cx, |library, cx| library.duplicate(id, cx, then));
    }

    /// Returns the step after a new note is in the library: scroll the list to its row. The
    /// list moves only when the row is not on the screen.
    fn scroll_to_new_row(&self, cx: &mut Context<Self>) -> impl FnOnce(Page, &mut App) + 'static {
        let sidebar = cx.entity().downgrade();
        move |page, cx| {
            let _ = sidebar.update(cx, |sidebar, cx| {
                // The library opened the pages above the new note, thus the note has a row.
                let Some(row) = sidebar.library.read(cx).row_of(page.id()) else {
                    return;
                };
                sidebar.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
                cx.notify();
            });
        }
    }
}
