//! The signatures of the shortcuts module: the Markdown shortcuts that change the block type
//! while the user types (PRD E3).

use crate::contract::blocks::BlockKind;

/// A Markdown shortcut at the start of a text block, for example `# ` or `- `.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockShortcut {
    block_kind: BlockKind,
    shortcut_byte_length: usize,
}

impl BlockShortcut {
    /// Makes a shortcut. `shortcut_byte_length` is the length of the typed shortcut, in bytes.
    pub const fn new(block_kind: BlockKind, shortcut_byte_length: usize) -> Self {
        Self {
            block_kind,
            shortcut_byte_length,
        }
    }

    /// Returns the block type that the shortcut gives.
    pub const fn block_kind(self) -> BlockKind {
        self.block_kind
    }

    /// Returns the number of bytes to delete at the start of the block.
    pub const fn shortcut_byte_length(self) -> usize {
        self.shortcut_byte_length
    }
}

/// Finds the Markdown shortcut that the user typed.
///
/// Each implementation must give the shortcuts of Notion. The editor of each device calls it
/// after each typed character in a text block.
pub trait BlockShortcutFinder {
    /// Returns the shortcut, if the text from the start of the block to the caret is one.
    fn find_block_shortcut(&self, text_before_caret: &str) -> Option<BlockShortcut>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::blocks::HeadingLevel;

    #[test]
    fn shortcut_gives_its_block_type_and_its_length() {
        let shortcut = BlockShortcut::new(BlockKind::Heading(HeadingLevel::Two), 3);
        assert_eq!(shortcut.block_kind(), BlockKind::Heading(HeadingLevel::Two));
        assert_eq!(shortcut.shortcut_byte_length(), 3);
    }
}
