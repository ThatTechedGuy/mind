//! What: This file is responsible for an open note. It keeps the text of the note and saves the
//! changes to it.
//! Why: a tab, the side peek, and a second window can show the same note. They must edit one
//! text, or the last save would remove the changes of the other views. Mind must also save each
//! change within 1 s, and must not write to the disk at each key.
//! How: one GPUI entity for each open note, which the library shares with all the views of the
//! note. A view gives it an `Op`, and it tells all the views the op and the block that it
//! changed. The first change after a save starts a timer of 300 ms. Then one transaction saves
//! all the blocks that changed, came, or went in that time. When a view closes, or the app quits,
//! the changes that wait go to the database at once. The note also keeps the undo history, thus ⌘Z
//! in any view of the note undoes the last change to it. A rename of a page changes the links to it
//! here also, but it is no change of the user: ⌘Z does not take it back.
//!
//! A save holds the note until the database answers. When a save fails, the note tries again each
//! 5 s, and stays in the memory until the database has all its text. Thus the text of a closed note
//! is not lost: the note opens again with it.

use std::{collections::HashSet, time::Duration};

use gpui_kit::{Context, EntityId, EventEmitter, Task};
use mind_core::{PageId, PagesService};
use mind_editor::{BlockId, Document, History, Op, Rename, page_links, replace};

use crate::services::alert;

/// The time from the first change to its save. Changes in this time go in the same save.
const SAVE_DELAY: Duration = Duration::from_millis(300);

/// The time from a save that failed to the next try.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// The message of the alert when a save fails.
pub(super) const SAVE_FAILED: &str = "Mind could not save the note";

/// The event of a change of the text.
#[derive(Debug, Clone)]
pub struct Edited {
    /// The change.
    pub op: Op,
    /// The index of the block that the op changed, after the op.
    pub block: usize,
    /// The view that made the change. It moved its own caret. It is the note for a new title in
    /// the links.
    pub by: EntityId,
}

/// The event of a save: the database has the changes, such as a new link.
#[derive(Debug, Clone)]
pub struct Saved;

/// An open note.
pub struct Note {
    /// The note.
    id: PageId,
    /// The text of the note.
    document: Document,
    /// The blocks that changed, came, or went since the last save.
    unsaved: HashSet<BlockId>,
    /// The blocks in the saves that the database did not answer yet, and the number of these saves.
    sent: HashSet<BlockId>,
    saves: usize,
    /// The undo history. All the views of the note share it, as they share the text.
    history: History,
    /// The timer of the next save, while changes wait.
    save_timer: Option<Task<()>>,
    /// The tries after a save that failed, until the database has all the text.
    retry: Option<Task<()>>,
    /// The pages service that saves the text. `None` for a preview, which must never be saved.
    pages_service: Option<PagesService>,
}

impl Note {
    /// Makes the open note `id` with its text from the database. With no `pages_service`, the note only
    /// shows an old text, and nothing can save it over the text of now.
    pub fn new(id: PageId, document: Document, pages_service: Option<PagesService>) -> Self {
        Self {
            id,
            document,
            unsaved: HashSet::new(),
            sent: HashSet::new(),
            saves: 0,
            history: History::default(),
            save_timer: None,
            retry: None,
            pages_service,
        }
    }

    /// The text of the note.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Does `op`, which the view `by` made, keeps it for undo, tells the views, and saves the
    /// change within 300 ms. Returns the index of the block that the op changed.
    ///
    /// All the ops of one user action, such as a key or a paste, are one undo group. The
    /// action ends when GPUI is done with its event, thus the views need not say when it ends.
    pub fn edit(&mut self, op: Op, by: EntityId, cx: &mut Context<Self>) -> usize {
        if self.history.push(op.clone()) {
            let note = cx.weak_entity();
            cx.defer(move |cx| {
                let now = cx.background_executor().now();
                let _ = note.update(cx, |note, _| note.history.close(now));
            });
        }
        self.apply(op, by, cx)
    }

    /// Ends the current user action now, thus the next op starts a new undo group. A typed
    /// shortcut uses it: ⌘Z then takes back the shortcut, and the typed prefix stays.
    pub fn end_action(&mut self, cx: &Context<Self>) {
        self.history.end_typing(cx.background_executor().now());
    }

    /// Undoes the last undo group, or with `redo`, does the last undone group again. Returns
    /// each op that it did, with the index of the block that the op changed. The links to a renamed
    /// page keep the new title: the ops for them come after the others, and the views get them as a
    /// change of the note, not of the view `by`.
    pub fn undo(&mut self, redo: bool, by: EntityId, cx: &mut Context<Self>) -> Vec<(Op, usize)> {
        let undone = page_links::undo(&self.document, &mut self.history, redo);
        let (ops, renames) = undone.unwrap_or_default();
        let done = ops
            .into_iter()
            .map(|op| (op.clone(), self.apply(op, by, cx)))
            .collect();
        for op in renames {
            self.apply(op, cx.entity_id(), cx);
        }
        done
    }

    /// Gives the note the text of `document`, such as an old version, in one undo group. `by` made the
    /// change.
    pub fn replace(&mut self, document: &Document, by: EntityId, cx: &mut Context<Self>) {
        self.end_action(cx);
        for op in replace(&self.document, document) {
            self.edit(op, by, cx);
        }
    }

    /// Gives the links to the page of `rename` the new title. The database does the same with its
    /// own text, thus this saves nothing, and the note keeps the time of its last change.
    pub fn rename_links(&mut self, rename: Rename, cx: &mut Context<Self>) {
        let ops = page_links::rename(&self.document, &rename);
        let by = cx.entity_id();
        for op in ops.iter().cloned() {
            let block = self.document.apply(&op);
            cx.emit(Edited { op, block, by });
        }
        self.history.push_rename(rename, ops);
    }

    /// Does `op`, tells the views, and saves the change within 300 ms. Returns the index of the
    /// block that the op changed.
    fn apply(&mut self, op: Op, by: EntityId, cx: &mut Context<Self>) -> usize {
        let block = self.document.apply(&op);
        op.changed_blocks(&self.document, block, |id| {
            self.unsaved.insert(id);
        });
        cx.emit(Edited { op, block, by });
        if self.save_timer.is_none() {
            self.save_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |note, cx| note.save_now(cx));
            }));
        }
        block
    }

    /// Sends the changes to the database thread, and returns the result of the save with the
    /// blocks that it saves. The database has the job when this returns, thus the save does not
    /// need the future. The caller calls `answered` after the answer. `None` when no change waits.
    pub fn save(
        &mut self,
    ) -> Option<(
        impl Future<Output = mind_core::Result<()>> + use<>,
        Vec<BlockId>,
    )> {
        let pages_service = self.pages_service.as_ref()?;
        if self.unsaved.is_empty() {
            return None;
        }
        self.save_timer = None;
        let ids: Vec<_> = self.unsaved.drain().collect();
        let saved = pages_service.save_changes(self.id, &self.document, ids.clone());
        self.sent.extend(&ids);
        self.saves += 1;
        Some((saved, ids))
    }

    /// As `save`, but also with the blocks of the saves that have no answer yet, because these can still
    /// fail. `None` when the database has all the text.
    pub(super) fn save_all(
        &mut self,
    ) -> Option<(
        impl Future<Output = mind_core::Result<()>> + use<>,
        Vec<BlockId>,
    )> {
        self.unsaved.extend(self.sent.drain());
        self.save()
    }

    /// Notes that a save of `save` or `save_all` has its answer.
    pub(super) fn answered(&mut self) {
        self.saves -= 1;
        if self.saves == 0 {
            self.sent.clear();
        }
    }

    /// Saves the changes now, such as when a view closes. When the save fails, an alert tells the
    /// user, and the note tries again.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        let Some((saved, ids)) = self.save() else {
            return;
        };
        // A strong handle: the last view can close before the answer.
        let note = cx.entity();
        cx.spawn(async move |_, cx| match saved.await {
            Ok(()) => note.update(cx, |note, cx| {
                note.answered();
                cx.emit(Saved);
            }),
            Err(error) => {
                cx.update(|cx| alert::show(SAVE_FAILED, &error, cx));
                note.update(cx, |note, cx| note.save_failed(ids, cx));
            }
        })
        .detach();
    }

    /// Keeps the blocks `ids` of a save that the database refused, and tries to save them again.
    pub(super) fn save_failed(&mut self, ids: Vec<BlockId>, cx: &mut Context<Self>) {
        self.answered();
        self.unsaved.extend(ids);
        self.save_again(cx);
    }

    /// Tries to save the changes each `RETRY_DELAY`, until no change waits. The user saw the alert
    /// of the first save, thus the next failures go only to the error output.
    fn save_again(&mut self, cx: &mut Context<Self>) {
        if self.retry.is_some() {
            return;
        }
        // A strong handle: the note must stay while the database does not have its text. The note
        // keeps the task, thus the two hold each other until the last try drops the task.
        let note = cx.entity();
        self.retry = Some(cx.spawn(async move |_, cx| {
            loop {
                cx.background_executor().timer(RETRY_DELAY).await;
                let save = note.update(cx, |note, _| {
                    let save = note.save();
                    if save.is_none() {
                        note.retry = None;
                    }
                    save
                });
                let Some((saved, ids)) = save else {
                    return;
                };
                let saved = saved.await;
                note.update(cx, |note, _| {
                    note.answered();
                    if let Err(error) = saved {
                        eprintln!("mind: {SAVE_FAILED}: {error}");
                        note.unsaved.extend(ids);
                    }
                });
            }
        }));
    }
}

// Lets the views listen for `Edited`, and the library for `Saved`.
impl EventEmitter<Edited> for Note {}
impl EventEmitter<Saved> for Note {}
