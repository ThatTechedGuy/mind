//! What: This file is responsible for the links between the notes. It gives the links to a renamed
//! note its new title, and it gives the notes that link to a note.
//! Why: the title input renames the note at each key. A write of all the links at each key would
//! keep the disk busy, and a link must also change in a note that is not open.
//! How: `rename` keeps the old title and starts a timer, which each key starts again. At its end,
//! the open notes change their links in the memory, and one job changes the database. Both have the
//! same rules, thus they have the same text. The load of a note does not wait for the timer, thus
//! a note never opens with an old title. The database also keeps the old title until the job, thus
//! the next start does a job that did not run.

use std::{mem, time::Duration};

use gpui_kit::{Context, WeakEntity};
use mind_core::{Page, PageId};
use mind_editor::Rename;

use super::Library;
use crate::services::alert;

/// The time from the last key in a title to the change of the links.
const LINKS_DELAY: Duration = Duration::from_secs(1);

/// The message of the alert when the links keep the old title.
pub(super) const LINKS_NOT_UPDATED: &str = "Mind could not change the links to the page";

impl Library {
    /// Changes the links to the renamed notes when no key comes for `LINKS_DELAY`.
    pub(super) fn update_links_soon(&mut self, cx: &mut Context<Self>) {
        self.links_timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINKS_DELAY).await;
            let _ = this.update(cx, |library, cx| library.update_links(cx));
        });
    }

    /// Changes the links to the renamed notes now, in the open notes and in the database.
    pub(super) fn update_links(&mut self, cx: &mut Context<Self>) {
        for (id, titles) in mem::take(&mut self.renamed) {
            let (from, to) = titles;
            // A title that the database refused is the old one again.
            let to = self.page(id).map_or(to, |page| page.title().to_owned());
            let page = id.into();
            for note in self.open_notes.values().filter_map(WeakEntity::upgrade) {
                let (from, to) = (from.clone(), to.clone());
                note.update(cx, |note, cx| {
                    note.rename_links(Rename { page, from, to }, cx)
                });
            }
        }
        let updated = self.pages_service.update_links();
        self.when_answered(cx, async move |_, cx| {
            if let Err(error) = updated.await {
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
