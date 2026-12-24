//! What: This file is responsible for Undo of the last step on the page tree. A step is a move to
//! the Trash, or a drag of a note to a new place in the tree or in the favourites, or a
//! change of an assistant.
//! Why: one click or one drag can change many notes, and the Undo bar takes the step back. ⌘Z stays
//! with the text of the note.
//! How: the library keeps only the last step, because the bar shows only the last step. The step
//! keeps what the change gave back: the old places of a move, or all the pages that went to the
//! Trash, also the pages inside the page that the user picked. Thus Undo puts back the exact old
//! state, and a page that was in the Trash before the step stays there.

use gpui_kit::{App, Context, Entity, WeakEntity};
use mind_core::{ChangeId, FavouritePlace, PageId, PagePlace};

use super::{Library, LibraryEvent};
use crate::services::{alert, database::OpenDatabase};

/// The last step on the tree, with the state from before it.
pub(super) enum UndoStep {
    /// The notes went to the Trash. The database keeps their places.
    Trash(Vec<PageId>),
    /// The note `id` moved. `places` has its old place, and the old places of the notes that made
    /// room for it. `next` was the note after it, or `None` when it was the last one.
    Move {
        id: PageId,
        next: Option<PageId>,
        places: Vec<PagePlace>,
    },
    /// A favourite moved. These are the old places of the favourites that changed.
    MoveFavourite(Vec<FavouritePlace>),
    /// An assistant changed notes. The database keeps the old values.
    Assistant(ChangeId),
}

impl Library {
    /// Takes the last step back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        match self.last_step.take() {
            Some(UndoStep::Trash(ids)) => {
                let databases = self.forget_restore(&ids, cx);
                let this = cx.weak_entity();
                self.restore(ids, cx, move |restored, ids, cx| {
                    if restored {
                        return;
                    }
                    for (database, redo) in databases {
                        database.update(cx, |database, _| database.keep_restore(redo, ids.clone()));
                    }
                    // The Undo bar shows again, thus the user can try again.
                    let _ = this.update(cx, |library, cx| {
                        if library.last_step.is_none() {
                            cx.emit(LibraryEvent::Trashed(ids.iter().copied().collect()));
                            library.last_step = Some(UndoStep::Trash(ids));
                        }
                    });
                });
            }
            Some(UndoStep::Move {
                id,
                next,
                mut places,
            }) => {
                self.tree.set_places(places.clone());
                // A copy of a note since the move can have given the notes around the old place
                // new keys. Then the old key is not in front of `next`.
                places.extend(
                    next.and_then(|next| self.tree.places_before(id, next))
                        .into_iter()
                        .flatten(),
                );
                self.set_places(places, cx);
                self.tree_changed(cx);
            }
            Some(UndoStep::MoveFavourite(places)) => {
                self.set_favourite_places(places, cx);
                self.tree_changed(cx);
            }
            Some(UndoStep::Assistant(id)) => self.undo_assistant(id, cx),
            None => {}
        }
    }

    /// Takes the restore of the notes `ids` out of the undo history of the open databases, because these
    /// notes are not in the Trash. Else the next ⌘Z in a database would do nothing.
    /// Returns the databases that had it, and whether it was a step of Redo.
    pub(super) fn forget_restore(
        &self,
        ids: &[PageId],
        cx: &mut Context<Self>,
    ) -> Vec<(Entity<OpenDatabase>, bool)> {
        let databases = self.open_databases.values().filter_map(WeakEntity::upgrade);
        databases
            .filter_map(|database| {
                let redo = database.update(cx, |database, _| database.forget_restore(ids))?;
                Some((database, redo))
            })
            .collect()
    }

    /// Takes the notes `ids` out of the Trash again. They come back to their places in the tree, with
    /// their icon and favourite. After the answer, `done` gets whether they came back, and `ids`.
    pub(in crate::services) fn restore(
        &mut self,
        ids: Vec<PageId>,
        cx: &mut Context<Self>,
        done: impl FnOnce(bool, Vec<PageId>, &mut App) + 'static,
    ) {
        self.restores += 1;
        let restored = self.write().restore(ids.clone());
        self.when_answered(cx, async move |this, cx| match restored.await {
            Ok(pages) => {
                cx.update(|cx| done(true, ids, cx));
                let _ = this.update(cx, |library, cx| {
                    library.restores -= 1;
                    // shortcut: when the database refuses a title and the page goes to the Trash before
                    // `reload` answers, the links keep the refused title after this; keep the titles of
                    // the removed pages and compare them here if a user finds such a link.
                    library.tree.restore(pages);
                    cx.emit(LibraryEvent::Restored);
                    library.tree_changed(cx);
                });
            }
            Err(error) => {
                cx.update(|cx| {
                    alert::show("Mind could not take the note out of the Trash", &error, cx);
                    done(false, ids, cx);
                });
                let _ = this.update(cx, |library, _| library.restores -= 1);
            }
        });
    }
}
