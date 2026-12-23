//! What: This file is responsible for the Trash in the library. It lists the pages in the Trash, takes
//! them out, deletes them for ever, and removes the pages that are there for 30 days.
//! Why: a page can leave the Trash from its screen, from the Undo bar, or by its age. No Undo can then
//! promise to bring back a page that is gone, in any window.
//! How: each change goes to the pages service, and the answer goes to the views as a `LibraryEvent`. A
//! page that leaves the Trash also leaves the last step of the Undo bar and the undo history of the
//! open databases. The removal by age runs at the start, and then each hour, because Mind can stay
//! open for days.

use std::{
    collections::HashSet,
    time::{Duration, SystemTime},
};

use gpui_kit::Context;
use mind_core::{PageId, TrashedPage};

use super::{Library, LibraryEvent, undo::UndoStep};
use crate::services::alert;

/// The time between two removals of the pages that are too old.
const REMOVE_EACH: Duration = Duration::from_secs(60 * 60);

impl Library {
    /// Returns the pages in the Trash that match `text`, or all of them for an empty text, the last one
    /// that went there first.
    pub fn trashed(
        &self,
        text: &str,
    ) -> impl Future<Output = mind_core::Result<Vec<TrashedPage>>> + use<> {
        self.pages_service.trashed(text)
    }

    /// Takes the pages `ids`, which went to the Trash in one step, out of it.
    pub fn restore_trashed(&mut self, ids: Vec<PageId>, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        self.restore(ids, cx, move |restored, ids, cx| {
            // After an error, Undo can still take the pages back.
            if restored {
                let _ = this.update(cx, |library, cx| library.forget_trashed(&ids, cx));
            }
        });
    }

    /// Deletes the page `id` for ever, with the pages inside it that are in the Trash.
    pub fn delete(&mut self, id: PageId, cx: &mut Context<Self>) {
        let deleted = self.write().delete(id);
        self.when_answered(cx, async move |this, cx| match deleted.await {
            Ok(gone) => {
                let _ = this.update(cx, |library, cx| {
                    library.forget_trashed(&gone, cx);
                    library.show_deleted(cx);
                });
            }
            Err(error) => {
                cx.update(|cx| alert::show("Mind could not delete the page", &error, cx));
            }
        });
    }

    /// Tells the views that pages are gone. The tree loads again, because a page that was inside one of
    /// them, and that the user restored alone, is now at the top level.
    fn show_deleted(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
        cx.emit(LibraryEvent::Deleted);
    }

    /// Whether the Undo bar has a step to take back.
    pub fn can_undo(&self) -> bool {
        self.last_step.is_some()
    }

    /// Takes the pages `ids` out of the steps of Undo, because they leave the Trash.
    fn forget_trashed(&mut self, ids: &[PageId], cx: &mut Context<Self>) {
        drop(self.forget_restore(ids, cx));
        if let Some(UndoStep::Trash(step)) = &mut self.last_step {
            let gone: HashSet<_> = ids.iter().collect();
            step.retain(|id| !gone.contains(id));
            if step.is_empty() {
                self.last_step = None;
            }
        }
    }

    /// Deletes the pages that are in the Trash for 30 days, now and then each hour.
    pub(super) fn remove_expired(&self, cx: &mut Context<Self>) {
        let mut removed = self.pages_service.delete_expired(SystemTime::now());
        cx.spawn(async move |this, cx| {
            loop {
                match removed.await {
                    Ok(0) => {}
                    Ok(_) => {
                        let _ = this.update(cx, |library, cx| library.show_deleted(cx));
                    }
                    Err(error) => cx.update(|cx| {
                        alert::show(
                            "Mind could not remove the old pages in the Trash",
                            &error,
                            cx,
                        );
                    }),
                }
                cx.background_executor().timer(REMOVE_EACH).await;
                let next = this.update(cx, |library, _| {
                    library.pages_service.delete_expired(SystemTime::now())
                });
                // It fails only when the library is gone.
                let Ok(next) = next else { return };
                removed = next;
            }
        })
        .detach();
    }
}
