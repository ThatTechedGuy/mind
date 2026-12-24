//! What: This file is responsible for the history of a page in the library. It gives the versions of a
//! page, and restores one of them.
//! Why: a tab, the side peek, and another window can show the page during a restore. All of them must
//! get the old text at once, and no typed text can be lost.
//! How: the open note first saves all its text, thus the version of now has it. The database then
//! restores the version, and the open note loads it as one edit, thus each view shows it and ⌘Z takes
//! it back. Text that the user typed during the restore stays. A new title goes the way
//! of a rename.

use gpui_kit::{AsyncApp, Context, Entity, Task};
use mind_core::{PageId, PageVersion, VersionId};
use mind_editor::Document;

use super::{Library, LibraryEvent};
use crate::services::{alert, note::Note};

impl Library {
    /// Returns the versions of the page `id`, the newest first. The first one is the page as it is now,
    /// with the text that waits for its save.
    pub fn versions(
        &self,
        id: PageId,
        cx: &mut Context<Self>,
    ) -> Task<mind_core::Result<Vec<PageVersion>>> {
        let (note, history) = (self.open_note(id), self.history_service.clone());
        cx.spawn(async move |_, cx| {
            save_all(note, cx).await;
            history.list(id).await
        })
    }

    /// Returns the title and the text of a version of the page `id`, for a preview. `None` is the page
    /// as it is now.
    pub fn version(
        &self,
        id: PageId,
        version: Option<VersionId>,
    ) -> impl Future<Output = mind_core::Result<(String, Document)>> + use<> {
        self.history_service.open(id, version)
    }

    /// Gives the page `id` the title and the text of its version `version`. The text of now first
    /// becomes a version. When the save of that text or the restore fails, an alert tells the user, and
    /// the page stays as it is.
    pub fn restore_version(&mut self, id: PageId, version: VersionId, cx: &mut Context<Self>) {
        // The version gets the titles of now in its links. The work starts after that job, because the
        // save of the text also waits for it.
        self.update_links(cx);
        let note = self.open_note(id);
        self.when_answered(cx, async move |this, cx| {
            // The save shows the alert when it fails.
            if save_all(note, cx).await {
                // This fails only when the library is gone.
                let _ = this.update(cx, |library, cx| library.restore_saved(id, version, cx));
            }
        });
    }

    /// Restores the version in the database, and then shows it in all the views.
    fn restore_saved(&mut self, id: PageId, version: VersionId, cx: &mut Context<Self>) {
        self.writes += 1;
        let restored = self.history_service.restore(id, version);
        let before = self.page(id).map(|page| page.title().to_owned());
        self.when_answered(cx, async move |this, cx| match restored.await {
            Ok((title, _)) => {
                let _ = this.update(cx, |library, cx| {
                    // A title that the user typed since is newer, and the database has it.
                    let now = library.page(id).map(|page| page.title().to_owned());
                    if now == before && now.as_ref() != Some(&title) {
                        library.show_title(id, &title, cx);
                    }
                    if let Some(note) = library.open_note(id) {
                        note.update(cx, |note, cx| note.reload(cx));
                    }
                    // The old text can have other links, thus the backlinks load again.
                    cx.emit(LibraryEvent::NoteSaved);
                });
            }
            Err(error) => {
                cx.update(|cx| alert::show("Mind could not restore the version", &error, cx));
            }
        });
    }
}

/// Saves all the text of `note`, and returns whether the database has it. The user can type in another
/// window while a save runs, and the next save then has that text.
async fn save_all(note: Option<Entity<Note>>, cx: &mut AsyncApp) -> bool {
    while let Some(note) = &note
        && let Some(waiting) = note.update(cx, |note, cx| note.save_now(cx))
    {
        let answer = waiting.clone().await;
        let failed = answer.is_err();
        note.update(cx, |note, cx| note.answered(&waiting, answer, cx));
        if failed {
            return false;
        }
    }
    true
}
