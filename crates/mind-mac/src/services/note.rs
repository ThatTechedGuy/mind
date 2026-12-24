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
//! database has, `saved`, and the ops since then. Thus `meet` can merge the text of the user with the new
//! text of the database, and the views get only the difference: the caret stays at its place. A save
//! that comes before the note knows of such a change gives that text back and writes nothing.

use std::{
    collections::{HashMap, HashSet},
    mem,
    time::Duration,
};

use gpui_kit::{Context, EntityId, EventEmitter, Task};
use mind_core::{KnownBlock, PageId, PagesService};
use mind_editor::{Block, BlockId, Document, History, Op, Rename, merge, page_links, turn};

use crate::services::alert;

/// The time from the first change to its save. Changes in this time go in the same save.
const SAVE_DELAY: Duration = Duration::from_millis(300);

/// The time from a save that failed to the next try.
const RETRY_DELAY: Duration = Duration::from_secs(5);

/// The message of the alert when a save fails.
pub(super) const SAVE_FAILED: &str = "Mind could not save the note";

/// The answer of the database to a save: see `PagesService::save_known`.
type Answer = mind_core::Result<Option<Document>>;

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
    /// The text that the database has, as far as the note knows.
    saved: Document,
    /// The ops that turn `saved` into `document`, and the number of them that the saves have.
    pending: Vec<Op>,
    pending_sent: usize,
    /// The blocks that changed, came, or went since the last save.
    unsaved: HashSet<BlockId>,
    /// The versions of the blocks in the saves that `saved` does not have yet, and the number of the
    /// saves with no answer.
    sent: HashMap<BlockId, KnownBlock>,
    saves: usize,
    /// The versions of the blocks with a link to a renamed page, with the old and the new title. The
    /// database changes the titles on its own, and that job can come later or fail.
    retitled: HashMap<BlockId, KnownBlock>,
    /// Whether the database did not take one of the saves, and no newer save has its blocks.
    refused: bool,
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
            saved: document.clone(),
            document,
            pending: Vec::new(),
            pending_sent: 0,
            unsaved: HashSet::new(),
            sent: HashMap::new(),
            saves: 0,
            retitled: HashMap::new(),
            refused: false,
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
        self.know_titles(&rename, ops.iter().map(Op::block).collect());
        for op in ops.iter().cloned() {
            let block = self.document.apply(&op);
            // The database gets the same text on its own, thus no save has to send it.
            self.pending.push(op.clone());
            cx.emit(Edited { op, block, by });
        }
        self.history.push_rename(rename, ops);
    }

    /// Notes that the database can have each version of `blocks` with the old title of `rename` and also
    /// with the new one.
    fn know_titles(&mut self, rename: &Rename, blocks: HashSet<BlockId>) {
        let mut saved = versions(&self.saved, &blocks);
        for id in blocks {
            let retitled = self.retitled.entry(id).or_default();
            let mut old = mem::take(retitled);
            old.push(saved.remove(&id));
            old.extend(self.sent.get(&id).into_iter().flatten().cloned());
            for (before, block) in old.into_iter().flatten() {
                let mut text = Document::new(vec![block.clone()]);
                for op in page_links::rename(&text, rename) {
                    text.apply(&op);
                }
                for block in [block, text.blocks()[0].clone()] {
                    let version = Some((before, block));
                    if !retitled.contains(&version) {
                        retitled.push(version);
                    }
                }
            }
        }
    }

    /// Takes the text `theirs`, which the database has now, such as after a change of an assistant. The
    /// text that the user typed since the last save stays. ⌘Z takes the change back, as an edit.
    pub fn meet(&mut self, theirs: Document, cx: &mut Context<Self>) {
        if theirs == self.saved {
            return;
        }
        let base = with_known(&self.saved, &self.known(), &theirs);
        let merged = merge(&base, &self.document, &theirs);
        let ops = turn(&self.document, &merged);
        if !ops.is_empty() {
            self.end_action(cx);
            let by = cx.entity_id();
            for op in ops {
                self.history.push(op.clone());
                let block = self.document.apply(&op);
                cx.emit(Edited { op, block, by });
            }
            self.end_action(cx);
        }
        self.pending = turn(&theirs, &merged);
        self.pending_sent = 0;
        self.unsaved.clear();
        let mut text = theirs.clone();
        for op in &self.pending {
            let block = text.apply(op);
            op.changed_blocks(&text, block, |id| _ = self.unsaved.insert(id));
        }
        self.saved = theirs;
        // The saves on their way have an older text than this one.
        self.refused = !self.unsaved.is_empty() || self.saves > 0;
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
        self.pending.push(op.clone());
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

    /// The versions of the blocks that the database can have from the app itself, other than `saved`.
    fn known(&self) -> HashMap<BlockId, KnownBlock> {
        let mut known = self.retitled.clone();
        for (id, versions) in &self.sent {
            let all = known.entry(*id).or_default();
            all.extend(versions.iter().cloned());
        }
        known
    }

    /// Sends the changes to the database thread, and returns the result of the save with the
    /// blocks that it saves. The database has the job when this returns, thus the save does not
    /// need the future. The caller gives the answer to `answered`. `None` when no change waits.
    fn save(&mut self) -> Option<(impl Future<Output = Answer> + use<>, Vec<BlockId>)> {
        let pages_service = self.pages_service.as_ref()?;
        if self.unsaved.is_empty() {
            return None;
        }
        self.save_timer = None;
        let ids = mem::take(&mut self.unsaved);
        let (mut old, mut new) = (versions(&self.saved, &ids), versions(&self.document, &ids));
        let mut known = HashMap::with_capacity(ids.len());
        for &id in &ids {
            let sent = self.sent.entry(id).or_default();
            let mut all = vec![old.remove(&id)];
            all.extend(sent.iter().cloned());
            all.extend(self.retitled.get(&id).into_iter().flatten().cloned());
            known.insert(id, all);
            sent.push(new.remove(&id));
        }
        let saved = pages_service.save_known(self.id, &self.document, known);
        self.pending_sent = self.pending.len();
        self.refused = false;
        self.saves += 1;
        Some((saved, ids.into_iter().collect()))
    }

    /// As `save`, but also with the blocks of the saves that have no answer yet, because these can still
    /// fail. `None` when the database has all the text.
    pub(super) fn save_all(
        &mut self,
    ) -> Option<(impl Future<Output = Answer> + use<>, Vec<BlockId>)> {
        self.unsaved.extend(self.sent.keys());
        self.save()
    }

    /// Saves all the text when the app quits. No answer can come back to the note then, thus the merge
    /// with a change of another program is a part of the future.
    pub(super) fn save_last(
        &mut self,
    ) -> Option<impl Future<Output = mind_core::Result<()>> + use<>> {
        let (saved, _) = self.save_all()?;
        let service = self.pages_service.clone()?;
        let (id, base, known) = (self.id, self.saved.clone(), self.known());
        let mine = self.document.clone();
        Some(async move {
            if let Some(theirs) = saved.await? {
                let merged = merge(&with_known(&base, &known, &theirs), &mine, &theirs);
                service.save_merged(id, theirs, merged).await?;
            }
            Ok(())
        })
    }

    /// Takes the answer of the database to a save of the blocks `ids`: `None` when it has them, or the
    /// text of the page when another program changed one of them.
    pub(super) fn answered(
        &mut self,
        theirs: Option<Document>,
        ids: Vec<BlockId>,
        cx: &mut Context<Self>,
    ) {
        self.saves -= 1;
        if let Some(theirs) = theirs {
            self.unsaved.extend(ids);
            self.refused = true;
            return self.meet(theirs, cx);
        }
        if self.saves == 0 && !self.refused {
            self.sent.clear();
            for op in self.pending.drain(..self.pending_sent) {
                self.saved.apply(&op);
            }
            self.pending_sent = 0;
            debug_assert!(!self.pending.is_empty() || self.saved == self.document);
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
            Ok(theirs) => note.update(cx, |note, cx| {
                let merged = theirs.is_some();
                note.answered(theirs, ids, cx);
                match merged {
                    // The last view can be closed, thus this does not wait for a timer.
                    true => note.save_now(cx),
                    false => cx.emit(Saved),
                }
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
        self.failed(ids);
        self.save_again(cx);
    }

    /// Keeps the blocks `ids` of a save that failed for the next save.
    fn failed(&mut self, ids: Vec<BlockId>) {
        self.saves -= 1;
        self.unsaved.extend(ids);
        self.refused = true;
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
                note.update(cx, |note, cx| match saved {
                    Ok(theirs) => note.answered(theirs, ids, cx),
                    Err(error) => {
                        eprintln!("mind: {SAVE_FAILED}: {error}");
                        note.failed(ids);
                    }
                });
            }
        }));
    }
}

/// The blocks `ids` of `document`, each with the block before it.
fn versions(
    document: &Document,
    ids: &HashSet<BlockId>,
) -> HashMap<BlockId, (Option<BlockId>, Block)> {
    let mut before = None;
    let blocks = document.blocks().iter();
    let blocks = blocks.map(|block| (before.replace(block.id()), block));
    blocks
        .filter(|(_, block)| ids.contains(&block.id()))
        .map(|(before, block)| (block.id(), (before, block.clone())))
        .collect()
}

/// `saved` with the blocks of `known` that `theirs` has already. They come from the app itself, and are
/// no change of the other program.
fn with_known(
    saved: &Document,
    known: &HashMap<BlockId, KnownBlock>,
    theirs: &Document,
) -> Document {
    let arrived = theirs.blocks().iter().filter(|block| {
        let mut versions = known.get(&block.id()).into_iter().flatten().flatten();
        versions.any(|(_, known)| known == *block)
    });
    let arrived: HashMap<BlockId, &Block> = arrived.map(|block| (block.id(), block)).collect();
    let blocks = saved.blocks().iter();
    let blocks = blocks.map(|block| arrived.get(&block.id()).copied().unwrap_or(block));
    Document::new(blocks.cloned().collect())
}

// Lets the views listen for `Edited`, and the library for `Saved`.
impl EventEmitter<Edited> for Note {}
impl EventEmitter<Saved> for Note {}
