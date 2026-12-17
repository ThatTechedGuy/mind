//! What: This file is responsible for the rows of the list of the editor. A row is a block that
//! shows. The file changes the index of a block into an item of the list, and back.
//! Why: a closed toggle hides its children, thus the list has an item only for a block that
//! shows, and a closed toggle with 5,000 blocks costs no layout. Item 0 is the title. All the
//! other code asks this file for the item of a block, thus only this file knows the offset.
//! How: `Rows` keeps the indexes of the blocks that show, from `fold::shown`, and their ids. A
//! binary search gives the row of a block. After an op that changes a kind, a depth, or the list
//! of blocks, `update` makes the rows again in one pass. It keeps the rows at the start and at
//! the end that did not change, and splices only the rows between them. Thus a click on a toggle
//! adds or removes only the rows of its children, and the list keeps the heights of the others.
//! Typed text does not change the rows.

use std::ops::Range;

use gpui_kit::ListState;
use mind_editor::{BlockId, Document, fold};

/// The blocks that show, in the order of the page.
pub(super) struct Rows {
    /// The index of the block of each row.
    blocks: Vec<usize>,
    /// The id of the block of each row. `update` compares them with the new rows.
    ids: Vec<BlockId>,
}

impl Rows {
    /// The rows of `document`.
    pub fn new(document: &Document) -> Self {
        let blocks = fold::shown(document);
        let all = document.blocks();
        let ids = blocks.iter().map(|&block| all[block].id()).collect();
        Self { blocks, ids }
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// The item of the row that shows block `block`. A hidden block shows in the row of the
    /// closed toggle that hides it: the nearest row at or before it.
    pub fn item(&self, block: usize) -> usize {
        self.blocks.partition_point(|&shown| shown <= block).max(1)
    }

    /// The items of the rows of the blocks in `blocks`, which can be hidden.
    pub fn items(&self, blocks: Range<usize>) -> Range<usize> {
        let start = self.blocks.partition_point(|&shown| shown < blocks.start);
        let end = self.blocks.partition_point(|&shown| shown < blocks.end);
        start + 1..end + 1
    }

    /// The block of item `item`, or `None` for the title and for an item after the last row.
    pub fn block(&self, item: usize) -> Option<usize> {
        self.blocks.get(item.checked_sub(1)?).copied()
    }

    /// Makes the rows of `document` again, after an op, and splices the rows that changed into
    /// `list`.
    pub fn update(&mut self, document: &Document, list: &ListState) {
        let new = Self::new(document);
        let same_start = self
            .ids
            .iter()
            .zip(&new.ids)
            .take_while(|(old, new)| old == new)
            .count();
        let most_end = self.len().min(new.len()) - same_start;
        let same_end = self
            .ids
            .iter()
            .rev()
            .zip(new.ids.iter().rev())
            .take(most_end)
            .take_while(|(old, new)| old == new)
            .count();
        let old_rows = same_start..self.len() - same_end;
        let new_count = new.len() - same_end - same_start;
        if !old_rows.is_empty() || new_count > 0 {
            list.splice(old_rows.start + 1..old_rows.end + 1, new_count);
        }
        *self = new;
    }
}
