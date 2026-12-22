//! What: This file is responsible for the rename of a note in its row of the sidebar. It starts
//! from a double-click on the row, or from ⌘⇧R.
//! Why: as in Notion, the user changes a title where it shows, with no popover.
//! How: a GPUI Kit text input goes in the row, with all the title selected. Each change of its
//! text goes to the library at once, thus the tabs and the pages follow while the user types.
//! Enter ends the rename, and Esc ends it and puts back the title from before the rename. The
//! input also closes when it loses the focus, such as on a click in another place. "Rename" in
//! the menu opens a popover under the row in place of the input: see `rename_popover`.

use gpui_kit::{
    AppContext as _, Context, Entity, ScrollStrategy, Subscription, Window,
    base::input::{InputEvent, InputState},
};
use mind_core::PageId;

use super::{Section, Sidebar, shown};
use crate::components::UNTITLED;

/// The rename of one row: the note, its section, the input in its row, and the listener for
/// the input.
pub(super) struct Rename {
    pub(super) id: PageId,
    /// The title from before the rename, which Esc puts back.
    original: String,
    pub(super) section: Section,
    pub(super) input: Entity<InputState>,
    _events: Subscription,
}

impl Sidebar {
    /// Renames the note of the active tab in its row, as a double-click on the row does. The list
    /// first scrolls to the row when it is not on the screen. Returns false when the list does
    /// not show the note, because it is older than the notes in the list.
    pub fn rename_open_note(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.open else {
            return false;
        };
        let pages = self.library.read(cx).pages();
        let rows = shown(pages.len());
        let Some(row) = pages[rows].iter().position(|page| page.id() == id) else {
            return false;
        };
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        self.start_rename(id, Section::Private, window, cx);
        true
    }

    /// Puts a text input with the title of the note `id` in its row in `section`, and focuses
    /// it.
    pub(super) fn start_rename(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = self.library.read(cx);
        let Some(page) = library.pages().iter().find(|page| page.id() == id) else {
            return;
        };
        let title = page.title().to_owned();
        self.popover = None;
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(UNTITLED)
                .default_value(title.clone())
        });
        let events = cx.subscribe(&input, move |sidebar, input, event, cx| match event {
            InputEvent::Change => {
                let title = input.read(cx).value().to_string();
                sidebar
                    .library
                    .update(cx, |library, cx| library.rename(id, &title, cx));
            }
            // Enter, or a click in another place, ends the rename. The title is already saved.
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                sidebar.rename = None;
                cx.notify();
            }
            _ => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            // As in Notion, all the title is selected, thus typing replaces it.
            input.select_all(window, cx);
        });
        self.rename = Some(Rename {
            id,
            original: title,
            section,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Ends the rename and puts back the title from before it, in each view and in the database.
    pub(super) fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        if rename.input.read(cx).value() != rename.original {
            self.library.update(cx, |library, cx| {
                library.rename(rename.id, &rename.original, cx)
            });
        }
        cx.notify();
    }
}
