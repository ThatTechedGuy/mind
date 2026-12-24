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
//!
//! Another program, such as an assistant, can change the same note. The note keeps the text that the
//! database has, `saved`. To know it exactly, only one save is on its way at a time, and the change of
//! the links to a renamed page counts as a save. `reload` reads the text again when no save is on its
//! way, and `meet` merges it with the text of the user. A save that comes before the note knows of the
//! change writes nothing, and gives the text of the database to `meet`. The views get only the
//! difference, thus the caret stays at its place.

use std::{
    collections::{HashMap, HashSet},
    mem,
    rc::Rc,
    time::Duration,
};

use futures_util::{
    FutureExt as _,
    future::{LocalBoxFuture, Shared},
};
use gpui_kit::{Context, Entity, EntityId, EventEmitter, Task};
use mind_core::{Error, KnownBlock, PageId, PagesService};
use mind_editor::{BlockId, Document, History, Op, Rename, merge, page_links, turn};

use crate::services::alert;

/// The time from the first change to its save. Changes in this time go in the same save.
const SAVE_DELAY: Duration = Duration::from_millis(300);

/// The time from a save that failed to the next try.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// The message of the alert when a save fails.
const SAVE_FAILED: &str = "Mind could not save the note";

/// The result of a save: see `PagesService::save_known`.
type Answer = Result<Option<Document>, Rc<Error>>;

/// The wait for the answer to a save. The task of the save and the end of the app can both wait for it.
type Waiting = Shared<LocalBoxFuture<'static, Answer>>;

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

/// The event of a change from another program, which came in one step.
#[derive(Debug, Clone)]
pub struct Merged {
    /// The text before the change.
    pub before: Document,
    /// The ops from `mind_editor::turn`.
    pub ops: Vec<Op>,
}

/// The event of a new text in the database, thus the links of the note can be new.
#[derive(Debug, Clone)]
pub struct Saved;

/// A save on its way.
struct Sending {
    /// The text that the database has after the save.
    after: Document,
    /// The blocks that the save writes.
    blocks: HashSet<BlockId>,
    /// The renames that the database did in its links after this save.
    renames: Vec<Rename>,
    /// Whether it is a try after a save that failed. The user saw the alert of the first one, thus the next
    /// failures go only to the error output.
    again: bool,
    answer: Waiting,
}

/// An open note.
pub struct Note {
    /// The note.
    id: PageId,
    /// The text of the note.
    document: Document,
    /// The text that the database has, without the job on its way and without the changes of other
    /// programs that the note does not know yet.
    saved: Document,
    /// The blocks that changed, came, or went since the last save.
    unsaved: HashSet<BlockId>,
    /// The save on its way.
    sending: Option<Sending>,
    /// The number of jobs on their way that change the links in the database: see `rename_saved`.
    link_jobs: usize,
    /// The note itself, while its text waits for the end of these jobs. The last view can close before.
    waits: Option<Entity<Self>>,
    /// The number of saves and changes of the links until now. A text that the database read before one of
    /// them is too old for `meet`.
    jobs: u64,
    /// Whether to load the text again after the jobs on their way.
    is_old: bool,
    /// The undo history. All the views of the note share it, as they share the text.
    history: History,
    /// The timer of the next save, while changes wait.
    save_timer: Option<Task<()>>,
    /// The next try after a save that failed.
    retry: Option<Task<()>>,
    /// The pages service that saves the text. `None` for a preview, which must never be saved.
    pages_service: Option<PagesService>,
}

impl Note {
    /// Makes the open note `id` with its text from the database. With no `pages_service`, the note only
    /// shows an old text, and nothing can save it over the text of now. `link_jobs` is the number of jobs
    /// on their way that change the links in the database.
    pub fn new(
        id: PageId,
        document: Document,
        pages_service: Option<PagesService>,
        link_jobs: usize,
    ) -> Self {
        Self {
            id,
            saved: document.clone(),
            document,
            unsaved: HashSet::new(),
            sending: None,
            link_jobs,
            waits: None,
            jobs: 0,
            is_old: false,
            history: History::default(),
            save_timer: None,
            retry: None,
            pages_service,
        }
    }

    /// The id of the note.
    pub fn id(&self) -> PageId {
        self.id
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

    /// Gives the links to the page of `rename` the new title. The database does the same with its
    /// own text, thus this saves nothing, and the note keeps the time of its last change.
    pub fn rename_links(&mut self, rename: Rename, cx: &mut Context<Self>) {
        let ops = page_links::rename(&self.document, &rename);
        let by = cx.entity_id();
        for op in ops.iter().cloned() {
            // The database gets the same text on its own, thus no save has to send it.
            let block = self.document.apply(&op);
            cx.emit(Edited { op, block, by });
        }
        self.history.push_rename(rename, ops);
    }

    /// Notes that a job on its way gives the links in the database the new titles. The library then calls
    /// `links_renamed` with the answer.
    pub(super) fn rename_saved(&mut self) {
        self.link_jobs += 1;
        self.jobs += 1;
    }

    /// Takes the end of a job of `rename_saved`, with the renames that the database did. There are none
    /// after a job that failed.
    pub(super) fn links_renamed(&mut self, renames: &[Rename], cx: &mut Context<Self>) {
        self.link_jobs -= 1;
        for rename in renames {
            change_links(&mut self.saved, rename);
            if let Some(sending) = &mut self.sending {
                sending.renames.push(rename.clone());
            }
        }
        self.after_job(cx);
    }

    /// Loads the text again, such as after a change of an assistant. The text that the user typed since the
    /// last save stays. ⌘Z takes the change back, as an edit.
    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(pages_service) = &self.pages_service else {
            return;
        };
        if self.is_busy() {
            self.is_old = true;
            return;
        }
        let (text, jobs) = (pages_service.text(self.id), self.jobs);
        cx.spawn(async move |this, cx| {
            let text = text.await;
            let _ = this.update(cx, |note, cx| match text {
                Ok(text) if note.jobs == jobs => note.meet(text, cx),
                Ok(_) => note.reload(cx),
                Err(error) => alert::show("Mind could not load the note again", &error, cx),
            });
        })
        .detach();
    }

    /// Takes the text `theirs`, which the database has now, and merges it with the text of the user.
    fn meet(&mut self, theirs: Document, cx: &mut Context<Self>) {
        // A page that was deleted for ever has no block. Its views close when the tree loads again.
        if theirs == self.saved || theirs.blocks().is_empty() {
            return;
        }
        let merged = merge(&self.saved, &self.document, &theirs);
        let mut text = theirs.clone();
        self.unsaved.clear();
        for op in turn(&theirs, &merged) {
            let block = text.apply(&op);
            op.changed_blocks(&text, block, |id| _ = self.unsaved.insert(id));
        }
        self.saved = theirs;
        let ops = turn(&self.document, &merged);
        if !ops.is_empty() {
            self.end_action(cx);
            for op in &ops {
                self.history.push(op.clone());
            }
            self.end_action(cx);
            let before = mem::replace(&mut self.document, merged);
            cx.emit(Merged { before, ops });
        }
        cx.emit(Saved);
        if !self.unsaved.is_empty() {
            self.save_soon(cx);
        }
    }

    /// Does `op`, tells the views, and saves the change within 300 ms. Returns the index of the
    /// block that the op changed.
    fn apply(&mut self, op: Op, by: EntityId, cx: &mut Context<Self>) -> usize {
        let block = self.document.apply(&op);
        op.changed_blocks(&self.document, block, |id| {
            self.unsaved.insert(id);
        });
        cx.emit(Edited { op, block, by });
        self.save_soon(cx);
        block
    }

    /// Starts the timer of the next save, when it does not run.
    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.save_timer.is_none() {
            self.save_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |note, cx| note.save_now(cx));
            }));
        }
    }

    /// Whether a job on its way changes the text in the database.
    fn is_busy(&self) -> bool {
        self.sending.is_some() || self.link_jobs > 0
    }

    /// Whether a part of the text waits for its save.
    pub(super) fn is_unsaved(&self) -> bool {
        !self.unsaved.is_empty()
    }

    /// Saves the changes now, such as when a view closes. Returns the wait for the save on its way, or
    /// `None` when there is none. The text that waits goes to the database right after that save. When a
    /// save fails, an alert tells the user, and the note tries again.
    pub fn save_now(&mut self, cx: &mut Context<Self>) -> Option<Waiting> {
        self.save(false, cx)
    }

    /// As `save_now`. `again` tells whether it is a try after a save that failed.
    fn save(&mut self, again: bool, cx: &mut Context<Self>) -> Option<Waiting> {
        self.save_timer = None;
        if let Some(sending) = &self.sending {
            return Some(sending.answer.clone());
        }
        let pages_service = self.pages_service.as_ref()?;
        if self.unsaved.is_empty() {
            return None;
        }
        // A strong handle: the last view can close before the answer.
        let note = cx.entity();
        if self.link_jobs > 0 {
            self.waits = Some(note);
            return None;
        }
        let blocks = mem::take(&mut self.unsaved);
        let known = known(&self.saved, &blocks);
        let answer = pages_service.save_known(self.id, &self.document, known);
        let answer = async move { answer.await.map_err(Rc::new) };
        let answer = answer.boxed_local().shared();
        self.jobs += 1;
        self.sending = Some(Sending {
            after: self.document.clone(),
            blocks,
            renames: Vec::new(),
            again,
            answer: answer.clone(),
        });
        let waiting = answer.clone();
        cx.spawn(async move |_, cx| {
            let answer = waiting.clone().await;
            note.update(cx, |note, cx| note.answered(&waiting, answer, cx));
        })
        .detach();
        Some(answer)
    }

    /// Takes the answer of the database to the save `waiting`. When two wait for one save, the second one
    /// changes nothing.
    pub(super) fn answered(&mut self, waiting: &Waiting, answer: Answer, cx: &mut Context<Self>) {
        let sending = self.sending.take_if(|save| save.answer.ptr_eq(waiting));
        let Some(sending) = sending else {
            return;
        };
        let with_renames = |mut text: Document| {
            for rename in &sending.renames {
                change_links(&mut text, rename);
            }
            text
        };
        match answer {
            Ok(None) => {
                self.saved = with_renames(sending.after);
                cx.emit(Saved);
            }
            Ok(Some(theirs)) => {
                self.meet(with_renames(theirs), cx);
                // The last view can be closed, and the timer does not hold the note. `after_job` saves now.
                self.save_timer = None;
            }
            Err(error) => {
                self.unsaved.extend(sending.blocks);
                match sending.again {
                    true => eprintln!("mind: {SAVE_FAILED}: {error}"),
                    false => alert::show(SAVE_FAILED, &*error, cx),
                }
                self.save_again(cx);
            }
        }
        self.after_job(cx);
    }

    /// Goes on with the work that waited for the end of a job.
    fn after_job(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.waits = None;
        if mem::take(&mut self.is_old) {
            self.reload(cx);
        }
        // The last view can be closed, thus this does not wait for a timer.
        if self.save_timer.is_none() && self.retry.is_none() {
            self.save_now(cx);
        }
    }

    /// Tries to save the changes again after `RETRY_DELAY`.
    fn save_again(&mut self, cx: &mut Context<Self>) {
        // A strong handle: the note must stay while the database does not have its text. The note
        // keeps the task, thus the two hold each other until the task ends.
        let note = cx.entity();
        self.retry = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(RETRY_DELAY).await;
            note.update(cx, |note, cx| {
                note.retry = None;
                note.save(true, cx);
            });
        }));
    }

    /// Saves all the text when the app quits, after `renames`, which a job on its way gives the links. No
    /// answer can come back to the note then, thus the merge with a change of another program is a part of
    /// the future.
    pub(super) fn save_last(
        &mut self,
        renames: &[Rename],
    ) -> Option<impl Future<Output = Result<(), Rc<Error>>> + use<>> {
        let pages_service = self.pages_service.clone()?;
        let sending = self.sending.take();
        if sending.is_none() && self.unsaved.is_empty() {
            return None;
        }
        let (id, renames) = (self.id, renames.to_vec());
        let (mut saved, text) = (self.saved.clone(), self.document.clone());
        Some(async move {
            if let Some(sending) = sending
                && let Ok(None) = sending.answer.await
            {
                saved = sending.after;
            }
            for rename in &renames {
                change_links(&mut saved, rename);
            }
            pages_service.save_merged(id, saved, text).await?;
            Ok(())
        })
    }
}

/// Does in `document` what the database does in its links after `rename`.
fn change_links(document: &mut Document, rename: &Rename) {
    for op in page_links::rename(document, rename) {
        document.apply(&op);
    }
}

/// The blocks `ids` as `saved` has them.
fn known(saved: &Document, ids: &HashSet<BlockId>) -> HashMap<BlockId, KnownBlock> {
    let mut known: HashMap<BlockId, KnownBlock> = ids.iter().map(|id| (*id, None)).collect();
    let mut before = None;
    for block in saved.blocks() {
        if let Some(known) = known.get_mut(&block.id()) {
            *known = Some((before, block.clone()));
        }
        before = Some(block.id());
    }
    known
}

// Lets the views listen for `Edited` and `Merged`, and the library for `Saved`.
impl EventEmitter<Edited> for Note {}
impl EventEmitter<Merged> for Note {}
impl EventEmitter<Saved> for Note {}
