//! What: This file is responsible for the links between the notes. It gives the links to a renamed
//! note its new title, and it gives the notes that link to a note.
//! Why: the title input renames the note at each key. A write of all the links at each key would
//! keep the disk busy, and a link must also change in a note that is not open.
//! How: `rename` and `set_titles` keep the old title and start a timer, which each key starts
//! again. `reload` does the same for a title that the database refused, which goes back to the old
//! one. At the end of the timer, the open notes change their links in the memory, and one job
//! changes the database. Both have the same rules, thus they have the same text. The load of a note
//! does not wait for the timer, thus a note never opens with an old title. The database also keeps
//! the old title until the job, thus the next rename and the next start also do a job that failed.
//! Until then, `renames` has the renames of the open notes: a note that opens also gets them, and
//! the next job gets them for the text that a save wrote in between.

use std::{mem, time::Duration};

use gpui_kit::{App, Context, WeakEntity};
use mind_core::{Page, PageId};
use mind_editor::Rename;

use super::Library;
use crate::services::alert;

/// The time from the last key in a title to the change of the links.
const LINKS_DELAY: Duration = Duration::from_secs(1);

/// The message of the alert when the links keep the old title.
pub(super) const LINKS_NOT_UPDATED: &str = "Mind could not change the links to the page";

impl Library {
    /// Changes the links to the note `id` from its title `old` to `new` when no key comes for
    /// `LINKS_DELAY`.
    pub(super) fn update_links_soon(
        &mut self,
        id: PageId,
        old: String,
        new: &str,
        cx: &mut Context<Self>,
    ) {
        self.renamed.entry(id).or_insert((old, String::new())).1 = new.to_owned();
        self.links_timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINKS_DELAY).await;
            let _ = this.update(cx, |library, cx| library.update_links(cx));
        });
    }

    /// Changes the links to the renamed notes now in the open notes, and keeps the renames for the
    /// next job of the database.
    pub(super) fn update_open_links(&mut self, cx: &mut App) {
        for (id, (from, to)) in mem::take(&mut self.renamed) {
            let page = id.into();
            let rename = Rename { page, from, to };
            for note in self.open_notes.values().filter_map(WeakEntity::upgrade) {
                note.update(cx, |note, cx| note.rename_links(rename.clone(), cx));
            }
            self.renames.push(rename);
        }
    }

    /// Changes the links to the renamed notes now, in the open notes and in the database.
    pub(super) fn update_links(&mut self, cx: &mut Context<Self>) {
        self.update_open_links(cx);
        let done = self.renames.clone();
        let updated = self.pages_service.update_links(done.clone());
        self.link_jobs += 1;
        for note in self.open_notes.values().filter_map(WeakEntity::upgrade) {
            note.update(cx, |note, _| note.rename_saved());
        }
        self.when_answered(cx, async move |this, cx| {
            let updated = updated.await;
            let _ = this.update(cx, |library, cx| {
                library.link_jobs -= 1;
                let renamed = if updated.is_ok() { &done[..] } else { &[] };
                for note in library.open_notes.values().filter_map(WeakEntity::upgrade) {
                    note.update(cx, |note, cx| note.links_renamed(renamed, cx));
                }
                // After a newer rename, its own job has all of them.
                if updated.is_ok() && library.renames == done {
                    library.renames.clear();
                }
            });
            if let Err(error) = updated {
                cx.update(|cx| alert::show(LINKS_NOT_UPDATED, &error, cx));
            }
        });
    }

    /// Returns the notes that link to the note `id`, the last changed first.
    pub fn backlinks(
        &self,
        id: PageId,
    ) -> impl Future<Output = mind_core::Result<Vec<Page>>> + use<> {
        self.pages_service.backlinks(id)
    }
}
