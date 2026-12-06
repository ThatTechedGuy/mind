//! The operations that change an open page (PRD E6), and the changes that they cause.

use std::error::Error;
use std::fmt;
use std::ops::Range;

use crate::contract::blocks::{Block, BlockContent, BlockKey};
use crate::contract::inlines::{InlineMark, InlineMarkKind};
use crate::contract::pages::Page;

/// A position in a list of blocks: at the top level of a page, or among the child blocks of
/// one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPosition {
    parent_block: Option<BlockKey>,
    index: usize,
}

impl BlockPosition {
    /// Makes a position among the top-level blocks of the page. The first position is 0.
    pub const fn at_top_level(index: usize) -> Self {
        Self {
            parent_block: None,
            index,
        }
    }

    /// Makes a position among the child blocks of `parent_block`. The first position is 0.
    pub const fn in_parent_block(parent_block: BlockKey, index: usize) -> Self {
        Self {
            parent_block: Some(parent_block),
            index,
        }
    }

    /// Returns the block that contains the position, or `None` for the top level.
    pub const fn parent_block(self) -> Option<BlockKey> {
        self.parent_block
    }

    /// Returns the number of blocks before the position in its list.
    pub const fn index(self) -> usize {
        self.index
    }
}

/// One plain change to an open page.
///
/// A larger action is a list of operations. For example, the Enter key deletes the text after
/// the caret and inserts a block with that text.
///
/// The text of a block is its inline text, its code, its caption, or its raw Markdown.
/// A divider and a table have no text. Each byte offset is in UTF-8 bytes of that text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// Inserts text in the text of a block. Marks that contain the offset become longer.
    InsertText {
        /// The block to change.
        block: BlockKey,
        /// The position of the new text.
        byte_offset: usize,
        /// The text to insert.
        text: String,
    },
    /// Deletes a range of the text of a block, with the parts of the marks on it.
    DeleteText {
        /// The block to change.
        block: BlockKey,
        /// The range to delete.
        byte_range: Range<usize>,
    },
    /// Adds an inline mark to a range of the inline text of a block.
    AddMark {
        /// The block to change.
        block: BlockKey,
        /// The range that gets the mark.
        byte_range: Range<usize>,
        /// The mark to add.
        mark: InlineMark,
    },
    /// Removes each inline mark of one kind from a range of the inline text of a block.
    RemoveMark {
        /// The block to change.
        block: BlockKey,
        /// The range that loses the mark.
        byte_range: Range<usize>,
        /// The kind of mark to remove.
        mark_kind: InlineMarkKind,
    },
    /// Puts new content in the place of the content of a block. This can change the block type.
    ///
    /// A change to a table cell uses this operation with the changed table.
    ReplaceBlockContent {
        /// The block to change.
        block: BlockKey,
        /// The new block type and content.
        content: BlockContent,
    },
    /// Inserts blocks, with their child blocks, at a position.
    InsertBlocks {
        /// The position of the first new block.
        position: BlockPosition,
        /// The blocks to insert. Each key must be new in the page.
        blocks: Vec<Block>,
    },
    /// Removes blocks, with their child blocks.
    RemoveBlocks {
        /// The blocks to remove.
        blocks: Vec<BlockKey>,
    },
    /// Moves blocks, with their child blocks, to a position. The blocks keep their order.
    MoveBlocks {
        /// The blocks to move.
        blocks: Vec<BlockKey>,
        /// The position of the first moved block, in the page without the moved blocks.
        position: BlockPosition,
    },
    /// Puts a new YAML text in the place of the page properties.
    ReplacePropertiesYaml {
        /// The new YAML text, or `None` for a page with no properties.
        properties_yaml: Option<String>,
    },
    /// Puts a new page in the place of the full page, for a change that came from the page file.
    ReplacePage {
        /// The new page. A block that did not change keeps its key.
        page: Page,
    },
}

/// How a list of operations joins the undo history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UndoGrouping {
    /// The operations are a new undo step.
    StartNewStep,
    /// The operations join the last undo step, for example the next letter of a word.
    JoinLastStep,
}

/// One change that operations caused in an open page.
///
/// A view uses the changes to draw only the blocks that changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageChange {
    /// The page has a new block.
    BlockInserted(BlockKey),
    /// The page does not have this block now.
    BlockRemoved(BlockKey),
    /// The type or the content of a block changed.
    BlockContentChanged(BlockKey),
    /// A block is at a different position.
    BlockMoved(BlockKey),
    /// The YAML text of the page properties changed.
    PropertiesChanged,
    /// A new page is in the place of the page. Read all blocks again.
    PageReplaced,
}

/// The error for an operation that does not apply to the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationError {
    /// The page has no block with this key.
    BlockNotFound(BlockKey),
    /// A new block has a key that is in the page.
    BlockKeyInUse(BlockKey),
    /// The block is a divider or a table, which have no text.
    BlockHasNoText(BlockKey),
    /// The block has no inline text for a mark.
    BlockHasNoInlineText(BlockKey),
    /// The range is not a range of characters in the text of the block.
    TextRangeNotInBlock {
        /// The block of the operation.
        block: BlockKey,
        /// The range that is not correct.
        byte_range: Range<usize>,
    },
    /// The parent block has a type that cannot have child blocks.
    ChildBlocksNotAllowed(BlockKey),
    /// The position is after the end of its list of blocks.
    PositionNotInPage(BlockPosition),
    /// The position of a move is in a block that moves.
    BlockMovedIntoItself(BlockKey),
}

impl fmt::Display for OperationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlockNotFound(block) => {
                write!(formatter, "the page has no block {}", block.as_number())
            }
            Self::BlockKeyInUse(block) => write!(
                formatter,
                "the page already has a block {}",
                block.as_number()
            ),
            Self::BlockHasNoText(block) => {
                write!(formatter, "the block {} has no text", block.as_number())
            }
            Self::BlockHasNoInlineText(block) => write!(
                formatter,
                "the block {} has no text for an inline mark",
                block.as_number()
            ),
            Self::TextRangeNotInBlock { block, byte_range } => write!(
                formatter,
                "the range {}..{} is not a range of characters in the block {}",
                byte_range.start,
                byte_range.end,
                block.as_number()
            ),
            Self::ChildBlocksNotAllowed(block) => write!(
                formatter,
                "the block {} cannot have child blocks",
                block.as_number()
            ),
            Self::PositionNotInPage(position) => write!(
                formatter,
                "the position {} is after the end of its list of blocks",
                position.index()
            ),
            Self::BlockMovedIntoItself(block) => write!(
                formatter,
                "the block {} cannot move into itself",
                block.as_number()
            ),
        }
    }
}

impl Error for OperationError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_gives_its_parent_block_and_its_index() {
        let top_level = BlockPosition::at_top_level(3);
        assert_eq!(top_level.parent_block(), None);
        assert_eq!(top_level.index(), 3);

        let parent = BlockKey::from_number(7);
        let nested = BlockPosition::in_parent_block(parent, 0);
        assert_eq!(nested.parent_block(), Some(parent));
        assert_eq!(nested.index(), 0);
    }

    #[test]
    fn error_message_names_the_block_and_the_range() {
        let error = OperationError::TextRangeNotInBlock {
            block: BlockKey::from_number(12),
            byte_range: 4..9,
        };
        assert_eq!(
            error.to_string(),
            "the range 4..9 is not a range of characters in the block 12"
        );
        assert_eq!(
            OperationError::BlockNotFound(BlockKey::from_number(5)).to_string(),
            "the page has no block 5"
        );
    }
}
