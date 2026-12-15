//! What: an open note: its text, and the save of the changes to it.
//! Why: a tab, the side peek, and a second window can show the same note. They must edit one
//! text, or the last save would remove the changes of the other views. Mind must also save each
//! change within 1 s, and must not write to the disk at each key.
//! How: one GPUI entity for each open note, which the library shares with all the views of the
//! note. A view gives it an `Op`, and it tells all the views the op and the block that it
//! changed. The first change after a save starts a timer of 300 ms. Then one transaction saves
//! all the blocks that changed, came, or went in that time. When the last view closes, or the app quits, the changes that wait
//! go to the database at once. The note also keeps the undo history, thus ⌘Z in any view of the
//! note undoes the last change to it.

use std::{collections::HashSet, time::Duration};

use gpui_kit::{Context, EntityId, EventEmitter, Task};
use mind_core::{PageId, PagesService};
use mind_editor::{BlockId, Document, History, Op};

use crate::services::alert;

/// The time from the first change to its save. Changes in this time go in the same save.
const SAVE_DELAY: Duration = Duration::from_millis(300);

/// The message of the alert when a save fails.
const SAVE_FAILED: &str = "Mind could not save the note";

/// The event of a change of the text.
#[derive(Debug, Clone)]
pub struct Edited {
    /// The change.
    pub op: Op,
    /// The index of the block that the op changed, after the op.
    pub block: usize,
    /// The view that made the change. It moved its own caret.
    pub by: EntityId,
}

/// An open note.
pub struct Note {
    /// The note.
    id: PageId,
    /// The text of the note.
    document: Document,
    /// The blocks that changed, came, or went since the last save.
    unsaved: HashSet<BlockId>,
    /// The undo history. All the views of the note share it, as they share the text.
    history: History,
    /// The timer of the next save, while changes wait.
    save_timer: Option<Task<()>>,
    /// The pages service that saves the text.
    pages_service: PagesService,
}

impl Note {
    /// Makes the open note `id` with its text from the database.
    pub fn new(
        id: PageId,
        document: Document,
        pages_service: PagesService,
        cx: &mut Context<Self>,
    ) -> Self {
        // When the last view closes, the timer stops with the note. Thus the changes go now.
        cx.on_release(|note, cx| {
            if let Some((saved, _)) = note.save() {
                cx.spawn(async move |cx| {
                    if let Err(error) = saved.await {
                        cx.update(|cx| alert::show(SAVE_FAILED, &error, cx));
                    }
                })
                .detach();
            }
        })
        .detach();
        Self {
            id,
            document,
            unsaved: HashSet::new(),
            history: History::default(),
            save_timer: None,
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
        self.history.close(cx.background_executor().now());
    }

    /// Undoes the last undo group, or with `redo`, does the last undone group again. Returns
    /// each op that it did, with the index of the block that the op changed.
    pub fn undo(&mut self, redo: bool, by: EntityId, cx: &mut Context<Self>) -> Vec<(Op, usize)> {
        let ops = if redo {
            self.history.redo()
        } else {
            self.history.undo()
        };
        ops.unwrap_or_default()
            .into_iter()
            .map(|op| (op.clone(), self.apply(op, by, cx)))
            .collect()
    }

    /// Does `op`, tells the views, and saves the change within 300 ms. Returns the index of the
    /// block that the op changed.
    fn apply(&mut self, op: Op, by: EntityId, cx: &mut Context<Self>) -> usize {
        let block = self.document.apply(&op);
        self.unsaved.insert(op.block());
        match &op {
            Op::SplitBlock { new, .. } => _ = self.unsaved.insert(*new),
            Op::JoinBlocks { second, .. } => _ = self.unsaved.insert(*second),
            Op::SetKinds { to, .. } => self.unsaved_from(block, to.len()),
            // Only the blocks with new styles, such as the two ends of a colour pick after ⌘A.
            Op::SetStyles { from, to, .. } => {
                let blocks = &self.document.blocks()[block..block + to.len()];
                let changed = blocks.iter().zip(from.iter().zip(to.iter()));
                self.unsaved.extend(
                    changed
                        .filter(|(_, (old, new))| old != new)
                        .map(|(block, _)| block.id()),
                );
            }
            Op::Indent { count, .. } | Op::MoveBlocks { count, .. } => {
                self.unsaved_from(block, *count);
            }
            Op::InsertBlocks { blocks, .. } | Op::RemoveBlocks { blocks, .. } => {
                self.unsaved.extend(blocks.iter().map(|block| block.id()));
            }
            Op::InsertText { .. } | Op::DeleteText { .. } => {}
        }
        cx.emit(Edited { op, block, by });
        if self.save_timer.is_none() {
            self.save_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |note, cx| note.save_now(cx));
            }));
        }
        block
    }

    /// Adds `count` blocks, from block `block` down the page, to the blocks that the next save
    /// saves.
    fn unsaved_from(&mut self, block: usize, count: usize) {
        let blocks = &self.document.blocks()[block..block + count];
        self.unsaved.extend(blocks.iter().map(|block| block.id()));
    }

    /// Sends the changes to the database thread, and returns the result of the save with the
    /// blocks that it saves. The database has the job when this returns, thus the save does not
    /// need the future. `None` when no change waits.
    pub fn save(
        &mut self,
    ) -> Option<(
        impl Future<Output = mind_core::Result<()>> + use<>,
        Vec<BlockId>,
    )> {
        if self.unsaved.is_empty() {
            return None;
        }
        self.save_timer = None;
        let ids: Vec<_> = self.unsaved.drain().collect();
        let saved = self
            .pages_service
            .save_changes(self.id, &self.document, ids.clone());
        Some((saved, ids))
    }

    /// Saves the changes now. When the save fails, an alert tells the user, and the blocks wait
    /// for the next save, thus a change after the error, such as on a disk with space again,
    /// saves them also. The text stays on the screen, thus the user can copy it.
    fn save_now(&mut self, cx: &mut Context<Self>) {
        let Some((saved, ids)) = self.save() else {
            return;
        };
        cx.spawn(async move |note, cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show(SAVE_FAILED, &error, cx));
                let _ = note.update(cx, |note, _| note.unsaved.extend(ids));
            }
        })
        .detach();
    }
}

// Lets the views listen for `Edited`.
impl EventEmitter<Edited> for Note {}
