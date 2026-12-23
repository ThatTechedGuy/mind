//! What: This file is responsible for Undo of the last step on the page tree. A step is a move to
//! the Trash, or a drag of a note to a new place in the tree or in the favourites.
//! Why: one click or one drag can change many notes, and the Undo bar takes the step back. ⌘Z stays
//! with the text of the note.
//! How: the library keeps only the last step, because the bar shows only the last step. The step
//! keeps what the change gave back: the old places of a move, or all the pages that went to the
//! Trash, also the pages inside the page that the user picked. Thus Undo puts back the exact old
//! state, and a page that was in the Trash before the step stays there.

use gpui_kit::Context;
use mind_core::{FavouritePlace, PageId, PagePlace};

use super::{Library, LibraryEvent};
use crate::services::alert;

/// The last step on the tree, with the state from before it.
pub(super) enum UndoStep {
    /// The notes went to the Trash. The database keeps their places.
    Trash(Vec<PageId>),
    /// The notes moved. These are their old places.
    Move(Vec<PagePlace>),
    /// A favourite moved. These are the old places of the favourites that changed.
    MoveFavourite(Vec<FavouritePlace>),
}

impl Library {
    /// Takes the last step back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        match self.last_step.take() {
            Some(UndoStep::Trash(ids)) => self.restore_trashed(ids, cx),
            Some(UndoStep::Move(places)) => {
                self.set_places(places, cx);
                self.tree_changed(cx);
            }
            Some(UndoStep::MoveFavourite(places)) => {
                self.set_favourite_places(places, cx);
                self.tree_changed(cx);
            }
            None => {}
        }
    }

    /// Takes the notes `ids` out of the Trash again. They come back to their places in the tree, with
    /// their icon and favourite.
    fn restore_trashed(&mut self, ids: Vec<PageId>, cx: &mut Context<Self>) {
        let restored = self.pages_service.restore(ids);
        cx.spawn(async move |this, cx| match restored.await {
            Ok(pages) => {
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
