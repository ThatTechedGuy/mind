//! What: This file is responsible for the new notes that the sidebar makes. They are an empty
//! note from "Create page" or a `+` button, and a copy of a note from "Duplicate" in its menu.
//! Why: the user must see the row of the new note, also when the list is longer than the window.
//! How: the sidebar asks the library for the note. The library adds it to the list when the
//! database answers, and then calls the sidebar back, which scrolls the list to its row.

use gpui_kit::{App, Context, ScrollStrategy};
use mind_core::{Page, PageId};

use super::{Sidebar, shown};

impl Sidebar {
    /// Makes a new note, then scrolls the list to its row.
    pub(super) fn create_page(&mut self, cx: &mut Context<Self>) {
        let then = self.scroll_to_new_row(cx);
        self.library
            .update(cx, |library, cx| library.create(cx, then));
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
                let library = sidebar.library.read(cx);
                // A new note has the newest id, thus it is always one of the shown notes.
                let Some(index) = library.position(page.id()) else {
                    return;
                };
                let first = shown(library.pages().len()).start;
                sidebar
                    .scroll
                    .scroll_to_item(index - first, ScrollStrategy::Nearest);
                cx.notify();
            });
        }
    }
}
