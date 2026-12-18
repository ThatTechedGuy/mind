//! What: This file is responsible for a block selection. A block selection is a range of whole
//! blocks with their children.
//! Why: as in Notion, the user selects many blocks, and then indents, changes, moves, or
//! removes all of them with one action. The Mac app and the iPhone app must select the same
//! blocks.
//! How: an anchor block, where the selection started, and a head block, which moves. The range
//! goes from the first of the two to the last, and on over the children of each block in it.
//! The functions of `outline` take this range, thus the blocks obey the rules of the depth. The
//! anchor and the head are always blocks that show, and the range holds the hidden children of
//! a closed toggle in it.

use std::ops::Range;

use crate::{Block, BlockKind, Document, Op};

/// A range of whole blocks, by their indexes. The anchor stays, and the head moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockSelection {
    /// The block where the selection started.
    pub anchor: usize,
    /// The block that moves with ⇧↑ and ⇧↓, or with a drag.
    pub head: usize,
}

impl BlockSelection {
    /// A selection of block `index` only, with its children.
    pub fn block(index: usize) -> Self {
        Self {
            anchor: index,
            head: index,
        }
    }

    /// The selected blocks: from the first of the anchor and the head to the last, and the
    /// children of each block in it. A block after them that is deeper than the least deep of
    /// them is a child of one of them.
    pub fn range(self, document: &Document) -> Range<usize> {
        let blocks = document.blocks();
        let (start, last) = (self.anchor.min(self.head), self.anchor.max(self.head));
        let least = blocks[start..=last]
            .iter()
            .map(Block::depth)
            .min()
            .unwrap_or(0);
        let after = last + 1;
        let end = blocks[after..]
            .iter()
            .position(|block| block.depth() <= least)
            .map_or(blocks.len(), |found| after + found);
        start..end
    }

    /// The selection with its head moved down, or up when `down` is false, as ⇧↓ and ⇧↑ do.
    /// The head skips the blocks that do not change the range, such as the children of a
    /// selected block, thus each step adds or removes a block. The head goes only to a block
    /// that shows: it goes past the hidden children of a closed toggle. At the edge of the
    /// page, it stays.
    pub fn extend(self, down: bool, document: &Document) -> Self {
        let blocks = document.blocks();
        let len = blocks.len();
        let range = self.range(document);
        let mut head = self.head;
        // Down from the last block of the range, the head first skips the children in the
        // range, with no walk over them: a block can have thousands of children.
        if down && head >= self.anchor {
            head = range.end - 1;
        }
        while let Some(next) = match down {
            true => {
                // Down from a closed toggle, the next row is after its hidden children.
                let depth = blocks[head].depth();
                let after = head + 1;
                let next = match blocks[head].kind().hides_children() {
                    true => blocks[after..]
                        .iter()
                        .position(|block| block.depth() <= depth)
                        .map_or(len, |found| after + found),
                    false => after,
                };
                (next < len).then_some(next)
            }
            // Up, the row above shows the block before the head, or hides it.
            false => head
                .checked_sub(1)
                .map(|before| document.shown_block(before)),
        } {
            head = next;
            let moved = Self { head, ..self };
            if moved.range(document) != range {
                return moved;
            }
        }
        self
    }

    /// The op that gives each selected block the kind `kind`, as Turn into does. A to-do keeps
    /// its check. `None` when
    /// all of them already have it, or for a divider: a divider holds no text, thus the text of
    /// the blocks would go out of sight.
    pub fn turn_into(self, document: &Document, kind: BlockKind) -> Option<Op> {
        if !kind.has_text() {
            return None;
        }
        let range = self.range(document);
        let blocks = &document.blocks()[range];
        let from: Vec<_> = blocks.iter().map(Block::kind).collect();
        let to: Vec<_> = from.iter().map(|old| kind.turn(*old)).collect();
        (from != to).then(|| Op::SetKinds {
            block: blocks[0].id(),
            from,
            to,
        })
    }
}
