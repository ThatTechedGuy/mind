//! What: This file is responsible for a document. A document is the blocks of one page, in their
//! order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. The list is flat: the depth of a block gives its indent, thus the
//! views draw the list directly. `shown` finds the blocks that show, `apply` does each
//! change, which is an `Op`, `columns` changes a column of a table, and `reorder` puts the
//! children of a block in a new order. This file has the
//! blocks, their children, and the numbers of the numbered items. The search for the block of
//! an id starts at the block of the last op, thus the ops of a paste into 1,000 cells do not
//! each walk the page from the top.

mod apply;
mod columns;
mod reorder;
mod shown;

use crate::{Block, BlockId, BlockKind};

/// The blocks of one page, in their order on the page.
#[derive(Debug, Clone, Default, Eq)]
pub struct Document {
    blocks: Vec<Block>,
    /// The index of the block of the last op. `index_of` starts its search there.
    near: usize,
}

/// Two documents are equal when they have the same blocks. The start of the search is not a
/// part of the page.
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.blocks == other.blocks
    }
}

impl Document {
    /// Makes a document from its blocks, in their order on the page.
    pub fn new(blocks: Vec<Block>) -> Self {
        Self { blocks, near: 0 }
    }

    /// The blocks, in their order on the page.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The index of the block with this id, when the document has it.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        // The ops of one action are often on blocks next to each other, such as the 1,000
        // cells of a column in a paste, and its undo goes back over them. Thus the search
        // starts at the block of the last op and goes out in both directions, one block each
        // way in each step.
        let near = self.near.min(self.blocks.len());
        let (before, after) = self.blocks.split_at(near);
        let mut down = after.iter().zip(near..);
        let mut up = before.iter().zip(0..near).rev();
        loop {
            let (below, above) = (down.next(), up.next());
            if below.is_none() && above.is_none() {
                return None;
            }
            if let Some((_, index)) = below.into_iter().chain(above).find(|(b, _)| b.id() == id) {
                return Some(index);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::Document;
    use crate::{Block, BlockId, Op, Spans};

    /// Unit test: after random inserts, removals, and typed text at random places, `index_of`
    /// finds each block at its place, and finds no block that went. The search starts at the
    /// block of the last op, thus the test also covers the first and the last block, and a
    /// start past the end after a removal.
    #[test]
    fn index_of_finds_each_block_after_random_ops() {
        let mut seed: u64 = 7;
        let mut random = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let block = || Block::new(BlockId::new(), String::new());
        let mut page = Document::new((0..40).map(|_| block()).collect());
        let mut gone = Vec::new();
        for _ in 0..2_000 {
            let blocks = page.blocks();
            let at = random(blocks.len());
            let before = at.checked_sub(1).map(|before| blocks[before].id());
            let op = match random(3) {
                0 => Op::InsertBlocks {
                    after: before,
                    blocks: (0..1 + random(3)).map(|_| block()).collect(),
                },
                // The page keeps at least 10 blocks.
                1 if blocks.len() > 10 => {
                    let end = (at + 1 + random(3)).min(blocks.len());
                    gone.extend(blocks[at..end].iter().map(Block::id));
                    Op::RemoveBlocks {
                        after: before,
                        blocks: blocks[at..end].to_vec(),
                    }
                }
                _ => Op::InsertText {
                    block: blocks[at].id(),
                    at: 0,
                    text: "a".to_owned(),
                    spans: Spans::default(),
                },
            };
            page.apply(&op);
            for (index, block) in page.blocks().iter().enumerate() {
                assert_eq!(page.index_of(block.id()), Some(index));
            }
            if let Some(&id) = gone.get(random(gone.len().max(1))) {
                assert_eq!(page.index_of(id), None);
            }
        }
    }
}
