//! What: This file is responsible for an open note of the iPhone app. It keeps the title and the
//! text, saves the changes, and tells Swift which rows changed.
//! Why: the rules of an edit are in `mind-editor`. Swift must only draw the rows and send what the
//! user did, also in a note of 10,000 blocks.
//! How: `Editor` holds a `Document`, its undo history, and the rows that show. Each call of Swift is
//! one user action and one undo group. It returns a `Change`: the rows that went and came, and the
//! place of the caret. Swift then asks for only the rows on the screen, one `Row` at a time. No call
//! waits for the disk. `save` sends the changes to the thread of the database, and Swift calls it a
//! short time after an edit. The files beside this one have the edits: `text` for the text of one
//! block, `blocks` for whole blocks, `parts` for the values of one kind, and `table` for tables.
//! `row` and `style` have the records.

mod blocks;
mod parts;
mod row;
mod style;
mod table;
mod text;

use std::{
    collections::{HashMap, HashSet},
    mem,
    ops::Range,
    sync::Mutex,
    time::Instant,
};

use boltffi::*;
use mind_core::{Page, PageId, PagesService};
use mind_editor::{
    BlockId, BlockSelection, Caret, Document, History, InlineStyle, Op, Selection, fold, outline,
    page_links, utf16,
};
use uuid::Uuid;

use crate::{MindError, lock};
use row::CodeColours;

pub use blocks::{KindChoice, kind_choices, kind_name};
pub use parts::{ArtifactPolicy, artifact_may_go, artifact_opens, artifact_policy, languages};
pub use row::{Row, RowKind, TableCell};
pub use style::{CodeRun, CodeToken, RichText, StyleRun, TextColour, TextMark, TextStyle};
pub use table::TableEntry;
pub use text::opens_link;

/// An open note.
#[export]
pub struct Editor {
    pages: PagesService,
    id: PageId,
    state: Mutex<State>,
}

/// The text of an open note, and what the views show of it.
struct State {
    title: String,
    /// True when the database does not have the title.
    title_unsaved: bool,
    document: Document,
    history: History,
    /// The blocks that changed, came, or went since the last save.
    unsaved: HashSet<BlockId>,
    /// The number of saves that wait for the database.
    saving: usize,
    /// The index and the id of the block of each row.
    rows: Vec<(usize, BlockId)>,
    /// True when an op of this action can change the rows.
    rows_changed: bool,
    /// The number of each block in its list. An op that changes the rows removes it.
    numbers: Option<Vec<usize>>,
    /// The style of the next typed text, after a style button with no selection, and the block and
    /// the byte offset of the caret at that time. Text at another place does not get it.
    typed_style: Option<(BlockId, usize, InlineStyle)>,
    /// The block and the byte offset of the "/" that opened the slash menu.
    slash: Option<(BlockId, usize)>,
    /// The first and the last block that the user selected.
    selected: Option<(BlockId, BlockId)>,
    /// The colours of each code block that showed.
    code: HashMap<BlockId, CodeColours>,
}

/// What an action changed. The rows from `start` on: `removed` rows went, and `inserted` rows came
/// in their place. The other rows keep their place, but their look can be new.
#[data]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    /// The first row that went or came.
    pub start: u32,
    /// The number of rows that went.
    pub removed: u32,
    /// The number of rows that came.
    pub inserted: u32,
    /// The new place of the caret, or `nil` when it stays.
    pub caret: Option<CaretPlace>,
}

/// A place of the caret.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaretPlace {
    /// The block. It can be a cell in the row of a table.
    pub block: Uuid,
    /// The row that shows the block.
    pub row: u32,
    /// The offset in the text of the block, in UTF-16.
    pub offset: u32,
}

impl Editor {
    /// The editor of `page` with its text `document`.
    pub(crate) fn new(page: &Page, document: Document, pages: PagesService) -> Self {
        let mut state = State {
            title: page.title().to_owned(),
            title_unsaved: false,
            document,
            history: History::default(),
            unsaved: HashSet::new(),
            saving: 0,
            rows: Vec::new(),
            rows_changed: false,
            numbers: None,
            typed_style: None,
            slash: None,
            selected: None,
            code: HashMap::new(),
        };
        state.rows = state.shown_rows();
        Self {
            pages,
            id: page.id(),
            state: Mutex::new(state),
        }
    }

    /// Does `action` as one user action, and returns what it changed. The action returns the new
    /// place of the caret, or `None` when the caret stays.
    fn change(&self, action: impl FnOnce(&mut State) -> Option<Caret>) -> Change {
        let mut state = lock(&self.state);
        let caret = action(&mut state);
        state.history.close(Instant::now());
        state.changed(caret)
    }
}

#[export]
impl Editor {
    /// The title. Empty means "Untitled".
    pub fn title(&self) -> String {
        lock(&self.state).title.clone()
    }

    /// Gives the note a new title. `save` writes it.
    pub fn set_title(&self, title: String) {
        let mut state = lock(&self.state);
        if state.title != title {
            state.title = title;
            state.title_unsaved = true;
        }
    }

    /// The number of rows.
    pub fn row_count(&self) -> u32 {
        lock(&self.state).rows.len() as u32
    }

    /// The row at `row`, or `nil` after the last row.
    pub fn row(&self, row: u32) -> Option<Row> {
        lock(&self.state).row(row as usize)
    }

    /// Undoes the last action, or with `redo`, does the last undone action again.
    pub fn undo(&self, redo: bool) -> Change {
        self.change(|state| {
            let (ops, renames) = page_links::undo(&state.document, &mut state.history, redo)?;
            state.slash = None;
            let caret = state.apply_to_end(ops);
            for op in &renames {
                state.apply(op);
            }
            caret
        })
    }

    /// Whether the database does not have all the changes.
    pub fn is_unsaved(&self) -> bool {
        let state = lock(&self.state);
        state.title_unsaved || !state.unsaved.is_empty() || state.saving > 0
    }

    /// Saves the changes, and waits for the saves before it. After a failure, the changes wait for
    /// the next save. Let it end: a save that stops early does not know whether the database has the
    /// changes.
    pub async fn save(&self) -> Result<(), MindError> {
        // The database has the jobs when this block ends. The lock must not stay over an `await`.
        let (title, blocks, ids) = {
            let mut state = lock(&self.state);
            let title = mem::take(&mut state.title_unsaved)
                .then(|| self.pages.rename(self.id, &state.title));
            let ids: Vec<_> = state.unsaved.drain().collect();
            let blocks = (!ids.is_empty()).then(|| {
                self.pages
                    .save_changes(self.id, &state.document, ids.clone())
            });
            state.saving += 1;
            (title, blocks, ids)
        };
        let title = match title {
            Some(title) => title.await,
            None => Ok(()),
        };
        let blocks = match blocks {
            Some(blocks) => blocks.await,
            // The database does its jobs in their order, thus this short read waits for the saves
            // before it.
            None => self.pages.edited(self.id).await.map(drop),
        };
        let mut state = lock(&self.state);
        state.saving -= 1;
        state.title_unsaved |= title.is_err();
        if blocks.is_err() {
            state.unsaved.extend(ids);
        }
        Ok(title.and(blocks)?)
    }
}

impl State {
    /// The index and the id of each block that shows.
    fn shown_rows(&self) -> Vec<(usize, BlockId)> {
        let blocks = self.document.blocks();
        let shown = fold::shown(&self.document).into_iter();
        shown.map(|index| (index, blocks[index].id())).collect()
    }

    /// Does `ops` in their order, and keeps them for undo.
    fn edit(&mut self, ops: impl IntoIterator<Item = Op>) {
        for op in ops {
            self.history.push(op.clone());
            self.apply(&op);
        }
    }

    /// Does the ops of a rule, and returns the caret of the rule.
    fn edit_to(&mut self, (ops, caret): (Vec<Op>, Caret)) -> Option<Caret> {
        self.edit(ops);
        Some(caret)
    }

    /// Does `ops`, and returns the place where an undo of a removal or a new block puts the caret.
    fn edit_to_end(&mut self, ops: Vec<Op>) -> Option<Caret> {
        for op in &ops {
            self.history.push(op.clone());
        }
        self.apply_to_end(ops)
    }

    /// Does `ops` with no change to the history, and returns the caret at the end of the last one.
    fn apply_to_end(&mut self, ops: Vec<Op>) -> Option<Caret> {
        let last = ops.into_iter().map(|op| (self.apply(&op), op)).last();
        last.map(|(block, op)| Caret::end_of(&op, block, &self.document))
    }

    /// Does `op`, and returns the index of the block that it changed.
    fn apply(&mut self, op: &Op) -> usize {
        let block = self.document.apply(op);
        op.changed_blocks(&self.document, block, |id| {
            self.unsaved.insert(id);
        });
        self.rows_changed |= !matches!(
            op,
            Op::InsertText { .. } | Op::DeleteText { .. } | Op::SetStyles { .. }
        );
        block
    }

    /// What the last action changed, with the caret at `caret`. The rows before the first and
    /// after the last difference stay.
    fn changed(&mut self, caret: Option<Caret>) -> Change {
        let mut change = Change::default();
        if mem::take(&mut self.rows_changed) {
            self.numbers = None;
            let new = self.shown_rows();
            let old = mem::take(&mut self.rows);
            let same = |(a, b): &(&(usize, BlockId), &(usize, BlockId))| a.1 == b.1;
            let start = old.iter().zip(&new).take_while(same).count();
            let (old_rest, new_rest) = (&old[start..], &new[start..]);
            let end = old_rest.iter().rev().zip(new_rest.iter().rev());
            let end = end.take_while(same).count();
            change.start = start as u32;
            change.removed = (old_rest.len() - end) as u32;
            change.inserted = (new_rest.len() - end) as u32;
            self.rows = new;
        }
        change.caret = caret.and_then(|caret| self.caret_place(caret));
        change
    }

    /// The place of `caret` for Swift. `None` when no row shows its block, or when the block has no
    /// text, such as in a note with only a divider.
    fn caret_place(&self, caret: Caret) -> Option<CaretPlace> {
        let block = self.document.blocks().get(caret.block)?;
        if !block.kind().has_text() {
            return None;
        }
        let shown = self.document.shown_block(caret.block);
        let row = self.rows.binary_search_by_key(&shown, |row| row.0).ok()?;
        Some(CaretPlace {
            block: block.id().uuid(),
            row: row as u32,
            offset: utf16::utf16_offset(block.text(), caret.offset) as u32,
        })
    }

    /// The index of the block `id`. A view can ask for a block that an edit just removed.
    fn index(&self, id: Uuid) -> Option<usize> {
        self.document.index_of(BlockId::from_uuid(id))
    }

    /// The selection from `start` to `end`, in UTF-16, in the block `id`.
    fn selection(&self, id: Uuid, start: u32, end: u32) -> Option<Selection> {
        let block = self.index(id)?;
        let text = self.document.blocks()[block].text();
        let caret = |at| Caret::new(block, utf16::byte_offset(text, at as usize));
        Some(Selection {
            anchor: caret(start),
            head: caret(end),
        })
    }

    /// The blocks that the user selected.
    fn block_selection(&self) -> Option<BlockSelection> {
        let (anchor, head) = self.selected?;
        Some(BlockSelection {
            anchor: self.document.index_of(anchor)?,
            head: self.document.index_of(head)?,
        })
    }

    /// The indexes of the blocks that the user selected, with their children.
    fn selected_range(&self) -> Option<Range<usize>> {
        Some(self.block_selection()?.range(&self.document))
    }

    /// The blocks that an action on block `block` changes: the selected blocks when `block` is one
    /// of them, or else `block` with its children.
    fn blocks_of(&self, block: usize) -> Range<usize> {
        outline::blocks_of(&self.document, self.block_selection(), block)
    }
}

#[cfg(test)]
mod tests;
