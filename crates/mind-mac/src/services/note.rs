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
            if let Some(saved) = note.save() {
                Self::alert_on_error(saved, cx);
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
        match op {
            Op::SplitBlock { new, .. } => self.unsaved.insert(new),
            Op::JoinBlocks { second, .. } => self.unsaved.insert(second),
            Op::InsertText { .. } | Op::DeleteText { .. } => false,
        };
        cx.emit(Edited { op, block, by });
        if self.save_timer.is_none() {
            self.save_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = this.update(cx, |note, cx| {
                    note.save_timer = None;
                    if let Some(saved) = note.save() {
                        Self::alert_on_error(saved, cx);
                    }
                });
            }));
        }
        block
    }

    /// Sends the changes to the database thread, and returns the result of the save. The
    /// database has the job when this returns, thus the save does not need the future. `None`
    /// when no change waits.
    pub fn save(&mut self) -> Option<impl Future<Output = mind_core::Result<()>> + use<>> {
        if self.unsaved.is_empty() {
            return None;
        }
        self.save_timer = None;
        // The blocks that the document has get their text, in the order of the page, with the
        // block before each. The other blocks went.
        let blocks = self.document.blocks();
        let (mut changed, mut removed) = (Vec::new(), Vec::new());
        for id in self.unsaved.drain() {
            match self.document.index_of(id) {
                Some(index) => changed.push(index),
                None => removed.push(id),
            }
        }
        changed.sort_unstable();
        let changed = changed
            .into_iter()
            .map(|index| {
                let before = index.checked_sub(1).map(|before| blocks[before].id());
                (blocks[index].id(), blocks[index].text().to_owned(), before)
            })
            .collect();
        Some(self.pages_service.save_blocks(self.id, changed, removed))
    }

    /// Shows an alert when `saved` fails. The text stays on the screen, thus the user can copy
    /// it.
    fn alert_on_error(
        saved: impl Future<Output = mind_core::Result<()>> + 'static,
        cx: &mut gpui_kit::App,
    ) {
        cx.spawn(async move |cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show("Mind could not save the note", &error, cx));
            }
        })
        .detach();
    }
}

// Lets the views listen for `Edited`.
impl EventEmitter<Edited> for Note {}
