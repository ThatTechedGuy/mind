//! The selection in the text of one block. A caret is a selection with no length.

use std::ops::Range;

use mind_core::contract::blocks::BlockKey;

/// A selection in the text of one block.
///
/// The anchor is the end that stays when the user extends the selection. The head is the end
/// that moves, and the caret shows there. Each offset is in UTF-8 bytes of the text of the block.
/// The selection does not examine the text. Its maker gives offsets between two characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextSelection {
    block: BlockKey,
    anchor_byte_offset: usize,
    head_byte_offset: usize,
}

impl TextSelection {
    /// Makes a selection from its anchor to its head. The head can be before the anchor.
    pub const fn new(block: BlockKey, anchor_byte_offset: usize, head_byte_offset: usize) -> Self {
        Self {
            block,
            anchor_byte_offset,
            head_byte_offset,
        }
    }

    /// Makes a caret: a selection with its anchor and its head at one offset.
    pub const fn from_caret(block: BlockKey, byte_offset: usize) -> Self {
        Self::new(block, byte_offset, byte_offset)
    }

    /// Returns the block that contains the selection.
    pub const fn block(self) -> BlockKey {
        self.block
    }

    /// Returns the offset of the end that stays when the selection becomes longer or shorter.
    pub const fn anchor_byte_offset(self) -> usize {
        self.anchor_byte_offset
    }

    /// Returns the offset of the end that moves. The caret shows at this offset.
    pub const fn head_byte_offset(self) -> usize {
        self.head_byte_offset
    }

    /// Returns the selected bytes, with the smaller offset first.
    pub fn byte_range(self) -> Range<usize> {
        let start = self.anchor_byte_offset.min(self.head_byte_offset);
        let end = self.anchor_byte_offset.max(self.head_byte_offset);
        start..end
    }

    /// Returns `true` if the selection has no length.
    pub const fn is_caret(self) -> bool {
        self.anchor_byte_offset == self.head_byte_offset
    }

    /// Returns `true` if the head is before the anchor.
    pub const fn is_reversed(self) -> bool {
        self.head_byte_offset < self.anchor_byte_offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: BlockKey = BlockKey::from_number(7);

    #[test]
    fn selection_gives_its_block_and_its_two_ends() {
        let selection = TextSelection::new(BLOCK, 2, 9);
        assert_eq!(selection.block(), BLOCK);
        assert_eq!(selection.anchor_byte_offset(), 2);
        assert_eq!(selection.head_byte_offset(), 9);
    }

    #[test]
    fn forward_selection_has_its_anchor_at_the_start_of_the_range() {
        let selection = TextSelection::new(BLOCK, 2, 9);
        assert_eq!(selection.byte_range(), 2..9);
        assert!(!selection.is_caret());
        assert!(!selection.is_reversed());
    }

    #[test]
    fn reversed_selection_has_its_head_at_the_start_of_the_range() {
        let selection = TextSelection::new(BLOCK, 9, 2);
        assert_eq!(selection.byte_range(), 2..9);
        assert!(!selection.is_caret());
        assert!(selection.is_reversed());
    }

    #[test]
    fn caret_is_an_empty_range_that_is_not_reversed() {
        let caret = TextSelection::from_caret(BLOCK, 4);
        assert_eq!(caret, TextSelection::new(BLOCK, 4, 4));
        assert_eq!(caret.byte_range(), 4..4);
        assert!(caret.is_caret());
        assert!(!caret.is_reversed());
    }
}
