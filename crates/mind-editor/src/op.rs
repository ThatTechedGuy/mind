//! What: an operation, one change to the text of a document.
//! Why: each edit must go to the screen, to the database, and later to undo and to sync. One
//! value for each edit gives all of them the same change, and the block that it changed.
//! How: an `Op` names its block by id, thus it stays correct when other blocks move. Offsets
//! are UTF-8 byte offsets in the text of the block, at character boundaries.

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
}

impl Op {
    /// The block that the op changes.
    pub fn block(&self) -> BlockId {
        match self {
            Self::InsertText { block, .. } | Self::DeleteText { block, .. } => *block,
        }
    }
}
