//! What: This file is responsible for Undo of the last step on the page tree. A step is a move to
//! the Trash, or a drag of a note to a new place.
//! Why: one click or one drag can change many notes, and the Undo bar takes the step back. ⌘Z stays
//! with the text of the note.
//! How: the library keeps only the last step, because the bar shows only the last step. The step
//! keeps what the tree gave back at the change, thus Undo puts back the exact old state.

use gpui_kit::Context;
use mind_core::{Page, PagePlace};

use super::{Library, LibraryEvent};
use crate::services::alert;

/// The last step on the tree, with the state from before it.
pub(super) enum UndoStep {
    /// The notes went to the Trash.
    Trash(Vec<Page>),
    /// The notes moved. These are their old places.
    Move(Vec<PagePlace>),
}

impl Library {
    /// Takes the last step back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        match self.last_step.take() {
            Some(UndoStep::Trash(pages)) => self.restore_trashed(pages, cx),
            Some(UndoStep::Move(places)) => {
                self.set_places(places, cx);
                self.tree_changed(cx);
            }
            None => {}
        }
    }

    /// Takes `pages` out of the Trash again. They come back to their places in the tree, with
    /// their icon and favourite.
    fn restore_trashed(&mut self, pages: Vec<Page>, cx: &mut Context<Self>) {
        let restored = self
            .pages_service
            .restore(pages.iter().map(Page::id).collect());
        cx.spawn(async move |this, cx| match restored.await {
            Ok(()) => {
                let _ = this.update(cx, |library, cx| {
                    library.tree.restore(pages);
                    cx.emit(LibraryEvent::Restored);
                    library.tree_changed(cx);
                });
            }
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not take the note out of the Trash", &error, cx);
            }),
        })
        .detach();
    }
}
