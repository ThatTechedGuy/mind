//! What: the caret, the place in a document where typed text goes.
//! Why: Backspace removes the character before the caret. A character that a person sees, such
//! as an emoji or a letter with an accent, can be many `char` values, and it must go as one.
//! How: a block index and a byte offset in the text of that block. A move by one character
//! goes to the next grapheme boundary of Unicode.

use unicode_segmentation::GraphemeCursor;

use crate::Document;

/// A place in a document: the index of a block and a byte offset in its text, at a character
/// boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Caret {
    /// The index of the block in the document.
    pub block: usize,
    /// The byte offset in the text of the block.
    pub offset: usize,
}

impl Caret {
    /// Makes a caret in block `block` at byte `offset`.
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }

    /// The caret one character to the left, in the same block. At the start of the block, the
    /// caret does not move.
    pub fn left(self, document: &Document) -> Self {
        let text = document.blocks()[self.block].text();
        let mut cursor = GraphemeCursor::new(self.offset, text.len(), true);
        // The cursor has all the text, thus it does not ask for more.
        let offset = cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0);
        Self::new(self.block, offset)
    }
}
