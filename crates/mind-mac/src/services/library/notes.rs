//! What: This file is responsible for the open notes in the library. It loads a note, keeps the notes
//! that a view shows, and saves them all when the app quits. It also reads the preview, the time of the
//! last change, and the counts of a note for the views.
//! Why: two views can show the same note, and they must edit one text. No text can be lost when the
//! app stops.
//! How: each note has one `Note` while a view shows it. A `Note` with text that the database does not
//! have also stays after its last view closed. A note that opens gets the renames that the links in the
//! database do not have yet: see `links`.

use std::{collections::HashSet, time::SystemTime};

use gpui_kit::{App, AppContext as _, Context, Entity, WeakEntity};
use mind_core::{Page, PageId, PageStats};
use mind_editor::Document;

use super::{Library, LibraryEvent, links::LINKS_NOT_UPDATED};
use crate::services::note::{Edited, Note, Saved};

impl Library {
    /// Loads the note `id` with its text, for a tab. The note counts as opened now. Its links to a
    /// renamed note already have the new title.
    pub fn open(
        &mut self,
        id: PageId,
        cx: &mut Context<Self>,
    ) -> impl Future<Output = mind_core::Result<(Page, Document)>> + use<> {
        if !self.renamed.is_empty() {
            self.update_links(cx);
        }
        self.pages_service.open(id)
    }

    /// Returns the open note `id`, for a view. When the note is not open, it is made from
    /// `document`, which the database gave. Else `document` is older than the open note, and
    /// the open note stays.
    ///
    /// shortcut: when another program changes the note between the read of `document` and this call, the note
    /// shows the older text until the next change from outside. A save still merges both. Load the text
    /// again here if a user sees it.
    pub fn note(&mut self, id: PageId, document: Document, cx: &mut Context<Self>) -> Entity<Note> {
        if let Some(note) = self.open_note(id) {
            return note;
        }
        // Forget the notes that closed.
        self.open_notes.retain(|_, note| note.upgrade().is_some());
        self.marks.retain(|id, _| self.open_notes.contains_key(id));
        self.load_marks(id, cx);
        let (pages_service, link_jobs) = (self.pages_service.clone(), self.link_jobs);
        let note = cx.new(|cx| {
            let mut note = Note::new(id, document, Some(pages_service), link_jobs);
            // The database can still have an old title, after a job that failed.
            for rename in &self.renames {
                note.rename_links(rename.clone(), cx);
            }
            note
        });
        cx.subscribe(&note, |_, _, _: &Saved, cx| {
            cx.emit(LibraryEvent::NoteSaved)
        })
        .detach();
        // A change of the user to the words of a marked line ends its mark. A new title in the links is no
        // such change.
        cx.subscribe(&note, |library, note, edit: &Edited, cx| {
            if !library.has_met_marks() || edit.by == note.entity_id() {
                return;
            }
            let document = note.read(cx).document();
            if !edit.op.changes_text(document) {
                return;
            }
            let mut blocks = HashSet::new();
            edit.op
                .changed_blocks(document, edit.block, |id| _ = blocks.insert(id));
            library.changed_met(&blocks, cx);
        })
        .detach();
        self.open_notes.insert(id, note.downgrade());
        note
    }

    /// Returns the first `count` paragraphs of the note `id`, for a preview.
    pub fn preview(
        &self,
        id: PageId,
        count: usize,
    ) -> impl Future<Output = mind_core::Result<Vec<String>>> + use<> {
        self.pages_service.preview(id, count)
    }

    /// Returns the time of the last change of the note `id`, for the bar of its tab.
    pub fn edited(
        &self,
        id: PageId,
    ) -> impl Future<Output = mind_core::Result<SystemTime>> + use<> {
        self.pages_service.edited(id)
    }

    /// Returns the time of the last change and the counts of words and characters of the note
    /// `id`, for its menu.
    pub fn stats(&self, id: PageId) -> impl Future<Output = mind_core::Result<PageStats>> + use<> {
        self.pages_service.stats(id)
    }

    /// Returns the note `id` when a view shows it, or when it has text that is not saved yet.
    pub fn open_note(&self, id: PageId) -> Option<Entity<Note>> {
        self.open_notes.get(&id).and_then(WeakEntity::upgrade)
    }

    /// Saves the text of all the open notes, and waits for all the writes before it also.
    pub(super) fn save_notes(&mut self, cx: &mut App) -> impl Future<Output = ()> + use<> {
        // shortcut: when the database refuses a title and the app quits before the answer, the links
        // keep the refused title; let this job read the titles first if a user finds such a link.
        // The database does the renames of the job on its way before the last saves.
        let renames = match self.link_jobs {
            0 => Vec::new(),
            _ => self.renames.clone(),
        };
        self.update_open_links(cx);
        let saves: Vec<_> = self
            .open_notes
            .values()
            .filter_map(WeakEntity::upgrade)
            .filter_map(|note| note.update(cx, |note, _| note.save_last(&renames)))
            .collect();
        let (pages_service, renames) = (self.pages_service.clone(), self.renames.clone());
        async move {
            for saved in saves {
                if let Err(error) = saved.await {
                    eprintln!("mind: the note was not saved: {error}");
                }
            }
            // The links get the new title after the saves, which can have the old one. The database does its
            // jobs in order, thus all the writes are done after this one.
            if let Err(error) = pages_service.update_links(renames).await {
                eprintln!("mind: {}: {error}", LINKS_NOT_UPDATED);
            }
        }
    }
}
