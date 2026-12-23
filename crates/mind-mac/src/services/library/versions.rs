//! What: This file is responsible for the history of a page in the library. It gives the versions of a
//! page, and restores one of them.
//! Why: a tab, the side peek, and another window can show the page during a restore. All of them must
//! get the old text at once, and no typed text can be lost.
//! How: the open note first saves all its text, thus the version of now has it. The database then
//! restores the version, and gives it back. The open note gets it as one edit, thus each view shows it
//! and ⌘Z takes it back. Text that the user typed during the restore goes with that edit, and ⌘Z
//! brings it back also. A new title goes the way of a rename.

use gpui_kit::{AppContext as _, Context, Entity};
use mind_core::{PageId, PageVersion, VersionId};
use mind_editor::Document;

use super::Library;
use crate::services::{
    alert,
    note::{Note, SAVE_FAILED},
};

impl Library {
    /// Returns the versions of the page `id`, the newest first. The first one is the page as it is now,
    /// with the text that waits for its save.
    pub fn versions(
        &self,
        id: PageId,
        cx: &mut Context<Self>,
    ) -> impl Future<Output = mind_core::Result<Vec<PageVersion>>> + use<> {
        if let Some(note) = self.open_note(id) {
            note.update(cx, |note, cx| note.save_now(cx));
        }
        self.history_service.list(id)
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

    /// Makes a note that shows `document`, an old text of the page `id`. The library does not keep it,
    /// thus the open note of the page stays as it is.
    pub fn preview_note(
        &self,
        id: PageId,
        document: Document,
        cx: &mut Context<Self>,
    ) -> Entity<Note> {
        let pages_service = self.pages_service.clone();
        cx.new(|_| Note::new(id, document, pages_service))
    }

    /// Gives the page `id` the title and the text of its version `version`. The text of now first
    /// becomes a version. When the save of that text or the restore fails, an alert tells the user, and
    /// the page stays as it is.
    pub fn restore_version(&mut self, id: PageId, version: VersionId, cx: &mut Context<Self>) {
        // The version gets the titles of now in its links.
        self.update_links(cx);
        let note = self.open_note(id);
        cx.spawn(async move |this, cx| {
            // The user can type in another window while a save runs. The restore starts only when no text
            // waits, and nothing can come between the last check and the job of the restore.
            while let Some(note) = &note
                && let Some((saved, blocks)) = note.update(cx, |note, _| note.save())
            {
                if let Err(error) = saved.await {
                    note.update(cx, |note, cx| note.save_failed(blocks, cx));
                    return cx.update(|cx| alert::show(SAVE_FAILED, &error, cx));
                }
            }
            // This fails only when the library is gone.
            let _ = this.update(cx, |library, cx| library.restore_saved(id, version, cx));
        })
        .detach();
    }

    /// Restores the version in the database, and then shows it in all the views.
    fn restore_saved(&mut self, id: PageId, version: VersionId, cx: &mut Context<Self>) {
        self.writes += 1;
        let restored = self.history_service.restore(id, version);
        let before = self.page(id).map(|page| page.title().to_owned());
        self.when_answered(cx, async move |this, cx| match restored.await {
            Ok((title, document)) => {
                let _ = this.update(cx, |library, cx| {
                    // A title that the user typed since is newer, and the database has it.
                    let now = library.page(id).map(|page| page.title().to_owned());
                    if now == before && now.as_ref() != Some(&title) {
                        library.show_title(id, &title, cx);
                    }
                    if let Some(note) = library.open_note(id) {
                        let by = cx.entity_id();
                        note.update(cx, |note, cx| {
                            note.replace(&document, by, cx);
                            for rename in &library.renames {
                                note.rename_links(rename.clone(), cx);
                            }
                        });
                    }
                });
            }
            Err(error) => {
                cx.update(|cx| alert::show("Mind could not restore the version", &error, cx));
            }
        });
    }
}
