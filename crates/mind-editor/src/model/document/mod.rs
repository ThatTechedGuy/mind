//! What: This file is responsible for a document. A document is the blocks of one page, in their
//! order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. The list is flat: the depth of a block gives its indent, thus the
//! views draw the list directly. `shown` finds the blocks that show, `apply` does each
//! change, which is an `Op`, `columns` changes a column of a table, and `reorder` puts the
//! children of a block in a new order. This file has the
//! blocks, their children, and the numbers of the numbered items.

mod apply;
mod columns;
mod reorder;
mod shown;

use crate::{Block, BlockId, BlockKind};

/// The blocks of one page, in their order on the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    blocks: Vec<Block>,
}

impl Document {
    /// Makes a document from its blocks, in their order on the page.
    pub fn new(blocks: Vec<Block>) -> Self {
        Self { blocks }
    }

    /// The blocks, in their order on the page.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The index of the block with this id, when the document has it.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|block| block.id() == id)
    }

    /// The index after the last child of block `index`: the first block after it that is not
    /// deeper than it, or the end of the page.
    pub fn children_end(&self, index: usize) -> usize {
        let depth = self.blocks[index].depth();
        let after = index + 1;
        self.blocks[after..]
            .iter()
            .position(|block| block.depth() <= depth)
            .map_or(self.blocks.len(), |found| after + found)
    }

    /// The number that each block shows, by the index of the block: from 1 for a numbered
    /// item, and 0 for the other blocks. The count goes over the numbered items at the same
    /// depth and skips their children, thus each level of a list has its own numbers. A block
    /// of another kind at the same depth, or a block at a smaller depth, starts the count
    /// again. One pass over the page, thus a view calls it one time after an edit.
    pub fn list_numbers(&self) -> Vec<usize> {
        // The last number at each depth, in the list of the current block.
        let mut counts: Vec<usize> = Vec::new();
        self.blocks
            .iter()
            .map(|block| {
                let depth = usize::from(block.depth());
                counts.resize(depth + 1, 0);
                counts[depth] = match block.kind() == BlockKind::NumberedItem {
                    true => counts[depth] + 1,
                    false => 0,
                };
                counts[depth]
            })
            .collect()
    }

    /// The index that the first block of `Op::MoveBlocks` had before the op, when the op moved
    /// `count` blocks from the place after block `from` to index `block`. `self` is the document
    /// after the op. A view that gets the op after the document did it needs the old place.
    ///
    /// # Panics
    ///
    /// When the document does not have block `from`.
    pub fn index_before_move(&self, from: Option<BlockId>, block: usize, count: usize) -> usize {
        let Some(from) = from else {
            return 0;
        };
        let at = self
            .index_of(from)
            .expect("the document has the block of the op");
        // Block `from` is now before the blocks that moved, or after them.
        match at < block {
            true => at + 1,
            false => at + 1 - count,
        }
    }
}
