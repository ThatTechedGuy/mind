//! What: an operation, one change to the text of a document.
//! Why: each edit must go to the screen, to the database, and later to undo and to sync. One
//! value for each edit gives all of them the same change, and the block that it changed.
//! How: an `Op` names its block by id, thus it stays correct when other blocks move. Offsets
//! are UTF-8 byte offsets in the text of the block, at character boundaries. A split and a
//! join keep the id of the second block, thus each is the undo of the other.

use crate::BlockId;

/// One change to the text of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Puts `text` into the block at byte `at`.
    InsertText {
        /// The block that changes.
        block: BlockId,
        /// The byte offset in the text of the block.
        at: usize,
        /// The new text. It has no line breaks.
        text: String,
    },
    /// Removes `text` from the block at byte `at`. The op keeps the text that it removes, thus
    /// an undo can put it back.
    DeleteText {
        /// The block that changes.
        block: BlockId,
        /// The byte offset in the text of the block.
        at: usize,
        /// The text that goes. The block has this text at `at`.
        text: String,
    },
    /// Cuts the block at byte `at`. The text after `at` goes into a new block `new`, which
    /// comes after the block.
    SplitBlock {
        /// The block that is cut. It keeps its id and the text before `at`.
        block: BlockId,
        /// The byte offset of the cut.
        at: usize,
        /// The id of the new block.
        new: BlockId,
    },
    /// Puts the text of block `second` at the end of block `block`, and removes `second`. Thus
    /// it is the undo of a split.
    JoinBlocks {
        /// The first block. It keeps its id, and gets the text of the second block.
        block: BlockId,
        /// The length of the text of the first block before the join.
        at: usize,
        /// The block after it, which goes.
        second: BlockId,
    },
}

impl Op {
    /// The block that the op changes. A join also removes the block after it, and a split
    /// also makes one.
    pub fn block(&self) -> BlockId {
        match self {
            Self::InsertText { block, .. }
            | Self::DeleteText { block, .. }
            | Self::SplitBlock { block, .. }
            | Self::JoinBlocks { block, .. } => *block,
        }
    }

    /// The op that undoes this op. A delete keeps its text and a join keeps its offset, thus
    /// each op has an exact inverse.
    pub fn inverse(&self) -> Self {
        match self.clone() {
            Self::InsertText { block, at, text } => Self::DeleteText { block, at, text },
            Self::DeleteText { block, at, text } => Self::InsertText { block, at, text },
            Self::SplitBlock { block, at, new } => Self::JoinBlocks {
                block,
                at,
                second: new,
            },
            Self::JoinBlocks { block, at, second } => Self::SplitBlock {
                block,
                at,
                new: second,
            },
        }
    }
}
