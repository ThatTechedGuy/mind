//! The text of a page file and the bytes of each block in it.

use std::error::Error;
use std::fmt;
use std::ops::Range;

use crate::contract::blocks::BlockKey;

/// The bytes of one block in the text of a page file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockSourceRange {
    block: BlockKey,
    byte_range: Range<usize>,
}

impl BlockSourceRange {
    /// Makes the range of a block.
    ///
    /// The range starts at the first byte of the block and ends after its last byte.
    /// It contains the ranges of the child blocks. It does not contain the line ending after
    /// the block.
    pub fn new(block: BlockKey, byte_range: Range<usize>) -> Self {
        Self { block, byte_range }
    }

    /// Returns the key of the block.
    pub fn block(&self) -> BlockKey {
        self.block
    }

    /// Returns the range of the block, in bytes of the page text.
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }
}

/// The text of a page file, and the range of each block in it.
///
/// Mind keeps the bytes of a page file. A save operation replaces only the range of each
/// changed block. Thus the bytes between the blocks and the bytes of each other block stay.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PageSource {
    text: String,
    block_ranges: Vec<BlockSourceRange>,
}

impl PageSource {
    /// Makes a page source.
    ///
    /// Give the block ranges in the order of the page: a block comes before its child blocks
    /// and before the next block.
    ///
    /// # Errors
    ///
    /// Returns an error if a range is not in the text or divides a character.
    pub fn new(
        text: String,
        block_ranges: Vec<BlockSourceRange>,
    ) -> Result<Self, InvalidBlockSourceRange> {
        for block_range in &block_ranges {
            let Range { start, end } = block_range.byte_range();
            let is_in_text = start <= end && end <= text.len();
            if !is_in_text || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                return Err(InvalidBlockSourceRange {
                    block: block_range.block(),
                    byte_range: start..end,
                    text_length: text.len(),
                });
            }
        }
        Ok(Self { text, block_ranges })
    }

    /// Returns the full text of the page file.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the range of each block, in the order of the page.
    pub fn block_ranges(&self) -> &[BlockSourceRange] {
        &self.block_ranges
    }

    /// Returns the full text and the block ranges as two values.
    pub fn into_text_and_block_ranges(self) -> (String, Vec<BlockSourceRange>) {
        (self.text, self.block_ranges)
    }
}

/// The error for a block range that is not a range of characters in the page text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidBlockSourceRange {
    block: BlockKey,
    byte_range: Range<usize>,
    text_length: usize,
}

impl InvalidBlockSourceRange {
    /// Returns the block of the range.
    pub fn block(&self) -> BlockKey {
        self.block
    }

    /// Returns the range that is not correct.
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }
}

impl fmt::Display for InvalidBlockSourceRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the range {}..{} of the block {} is not a range of characters in a page text of {} bytes",
            self.byte_range.start,
            self.byte_range.end,
            self.block.as_number(),
            self.text_length
        )
    }
}

impl Error for InvalidBlockSourceRange {}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_range(number: u64, byte_range: Range<usize>) -> BlockSourceRange {
        BlockSourceRange::new(BlockKey::from_number(number), byte_range)
    }

    #[test]
    fn source_keeps_the_text_and_the_range_of_each_block() {
        // `é` has 2 bytes. Thus the list item `- a` starts at byte 6.
        let text = String::from("# é\n\n- a\n  - b\n");
        let block_ranges = vec![
            block_range(0, 0..4),
            block_range(1, 6..15),
            block_range(2, 12..15),
        ];
        let source = PageSource::new(text.clone(), block_ranges.clone()).unwrap();
        assert_eq!(source.text(), text);
        assert_eq!(&source.text()[source.block_ranges()[0].byte_range()], "# é");
        assert_eq!(&source.text()[source.block_ranges()[2].byte_range()], "- b");
        assert_eq!(source.into_text_and_block_ranges(), (text, block_ranges));
    }

    #[test]
    fn source_accepts_an_empty_block_range() {
        assert!(PageSource::new(String::from("a"), vec![block_range(0, 1..1)]).is_ok());
    }

    #[test]
    fn source_refuses_a_range_that_is_not_in_the_text() {
        let error = PageSource::new(String::from("abc"), vec![block_range(4, 2..7)]).unwrap_err();
        assert_eq!(error.block(), BlockKey::from_number(4));
        assert_eq!(error.byte_range(), 2..7);
        assert_eq!(
            error.to_string(),
            "the range 2..7 of the block 4 is not a range of characters in a page text of 3 bytes"
        );
    }

    #[test]
    fn source_refuses_a_range_that_divides_a_character() {
        assert!(PageSource::new(String::from("é"), vec![block_range(0, 0..1)]).is_err());
    }
}
