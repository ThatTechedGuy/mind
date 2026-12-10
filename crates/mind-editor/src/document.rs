//! What: a document: the blocks of one page, in their order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. Each change is an `Op`, which `apply` does. The list is flat: the
//! depth of a block gives its indent, thus the views draw the list directly.

use crate::{Block, BlockId, BlockKind, Op};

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

    /// The index of the nearest block before block `index` that can hold the caret. A divider
    /// cannot, thus the caret goes past it.
    pub fn text_block_before(&self, index: usize) -> Option<usize> {
        self.blocks[..index]
            .iter()
            .rposition(|block| block.kind().has_text())
    }

    /// The index of the nearest block after block `index` that can hold the caret.
    pub fn text_block_after(&self, index: usize) -> Option<usize> {
        let after = index + 1;
        self.blocks[after..]
            .iter()
            .position(|block| block.kind().has_text())
            .map(|found| after + found)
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

    /// Does `op`, and returns the index of the block that it changed. For whole blocks that
    /// come or go, it is the index of the first of them.
    ///
    /// # Panics
    ///
    /// When the document does not have the block of the op, or the offset of the op is not at a
    /// character boundary of the text, or the block after a joined block is not `second`, or
    /// the page has fewer blocks than a change of kinds or an indent names, or an indent takes a
    /// depth out of the range of `u8`, or the blocks to add or remove are not after `after`.
    /// The editor makes each op from this document, thus a panic is an error in the editor.
    pub fn apply(&mut self, op: &Op) -> usize {
        let found = |id| {
            self.index_of(id)
                .expect("the document has the block of the op")
        };
        if let Op::InsertBlocks { after, blocks } = op {
            let index = after.map_or(0, |after| found(after) + 1);
            self.blocks.splice(index..index, blocks.iter().cloned());
            return index;
        }
        let index = found(op.block());
        let text = &mut self.blocks[index].text;
        match op {
            Op::InsertText { at, text: new, .. } => text.insert_str(*at, new),
            Op::DeleteText { at, text: old, .. } => {
                debug_assert_eq!(&text[*at..*at + old.len()], old);
                text.replace_range(*at..*at + old.len(), "");
            }
            Op::SplitBlock {
                at,
                new,
                kind,
                depth,
                ..
            } => {
                let rest = text.split_off(*at);
                let block = Block::new(*new, rest).with_kind(*kind, *depth);
                self.blocks.insert(index + 1, block);
            }
            Op::JoinBlocks { second: id, .. } => {
                let second = self.blocks.remove(index + 1);
                debug_assert_eq!(second.id(), *id);
                self.blocks[index].text.push_str(second.text());
            }
            Op::SetKinds { from, to, .. } => {
                for (block, (old, new)) in self.blocks[index..index + to.len()]
                    .iter_mut()
                    .zip(from.iter().zip(to))
                {
                    debug_assert_eq!(block.kind, *old);
                    block.kind = *new;
                }
            }
            Op::Indent { count, by, .. } => {
                for block in &mut self.blocks[index..index + count] {
                    block.depth = block
                        .depth
                        .checked_add_signed(*by)
                        .expect("an indent keeps each depth in the range of u8");
                }
            }
            Op::RemoveBlocks { after, blocks } => {
                debug_assert_eq!(*after, index.checked_sub(1).map(|i| self.blocks[i].id()));
                let removed = self.blocks.drain(index..index + blocks.len());
                debug_assert!(removed.eq(blocks.iter().cloned()));
            }
            Op::InsertBlocks { .. } => unreachable!("an insert returned above"),
        }
        index
    }
}
