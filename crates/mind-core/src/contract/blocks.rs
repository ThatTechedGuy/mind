//! The blocks of a page (PRD E1, E9, E11) and the values that identify a block.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::contract::inlines::InlineText;
use crate::contract::tables::Table;

/// The key of a block in an open page.
///
/// The key is only in memory. A page file does not contain it.
/// An operation and a view use the key to find the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockKey(u64);

impl BlockKey {
    /// Makes a key from the number that [`BlockKey::as_number`] returns.
    ///
    /// The bridge to Swift sends a key as a number.
    /// All other code gets its keys from a [`BlockKeySource`].
    pub const fn from_number(number: u64) -> Self {
        Self(number)
    }

    /// Returns the key as a number.
    pub const fn as_number(self) -> u64 {
        self.0
    }
}

/// The maker of block keys.
///
/// Each key from one source is different. Use one source for the full process.
/// Then no two blocks of the open pages have the same key.
#[derive(Debug, Default)]
pub struct BlockKeySource {
    next_number: AtomicU64,
}

impl BlockKeySource {
    /// Makes a source that starts at the first key.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a key that this source did not return before.
    pub fn make_block_key(&self) -> BlockKey {
        BlockKey(self.next_number.fetch_add(1, Ordering::Relaxed))
    }
}

/// The block ID that a page file gives to a block: the text after `^` (PRD S3).
///
/// Mind keeps each block ID and makes no block ID in v1.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockId(String);

impl BlockId {
    /// Makes a block ID from the text after `^`.
    pub fn new(id: &str) -> Self {
        Self(id.to_owned())
    }

    /// Returns the block ID as text, without `^`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The level of a heading or of a toggle heading.
///
/// A Heading 5 or a Heading 6 in a page file is a raw block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HeadingLevel {
    /// Heading 1.
    One,
    /// Heading 2.
    Two,
    /// Heading 3.
    Three,
    /// Heading 4.
    Four,
}

impl HeadingLevel {
    /// Each level, from Heading 1 to Heading 4.
    pub const ALL: [Self; 4] = [Self::One, Self::Two, Self::Three, Self::Four];

    /// Returns the level as a number from 1 to 4.
    pub const fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
        }
    }

    /// Returns the level for a number from 1 to 4, and `None` for each other number.
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.number() == number)
    }
}

/// The state of the box of a to-do block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToDoState {
    /// The box is empty: `- [ ]`.
    #[default]
    NotDone,
    /// The box has a check mark: `- [x]`.
    Done,
}

/// The state of a toggle, of a toggle heading, or of a callout that can close.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToggleState {
    /// The child blocks do not show: `-` in the page file.
    #[default]
    Closed,
    /// The child blocks show: `+` in the page file.
    Open,
}

/// The type of a callout: the text between `[!` and `]`, for example `note` or `warning`.
///
/// The types `toggle` and `toggle-h1` to `toggle-h4` are not callouts. They are toggles.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CalloutType(String);

impl CalloutType {
    /// Makes a callout type from the text between `[!` and `]`.
    pub fn new(callout_type: &str) -> Self {
        Self(callout_type.to_owned())
    }

    /// Returns the callout type as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The type of a block and the content that this type has.
///
/// The child blocks are not in the content. They are in the [`Block`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BlockContent {
    /// A paragraph of text.
    Text(InlineText),
    /// Heading 1 to Heading 4.
    Heading {
        /// The level of the heading.
        level: HeadingLevel,
        /// The text of the heading.
        text: InlineText,
    },
    /// One item of a bulleted list.
    BulletedListItem(InlineText),
    /// One item of a numbered list. The position of the item in its list gives its number.
    NumberedListItem(InlineText),
    /// One to-do item.
    ToDo {
        /// The state of the box.
        state: ToDoState,
        /// The text of the item.
        text: InlineText,
    },
    /// A toggle: `> [!toggle]- Title`. Its child blocks are the callout body.
    Toggle {
        /// Open or closed.
        state: ToggleState,
        /// The text on the first line.
        title: InlineText,
    },
    /// A toggle heading: `> [!toggle-h1]- Title` to `> [!toggle-h4]- Title`.
    ToggleHeading {
        /// The level of the heading.
        level: HeadingLevel,
        /// Open or closed.
        state: ToggleState,
        /// The text on the first line.
        title: InlineText,
    },
    /// A quote. The first paragraph is the text. The other blocks in the quote are child blocks.
    Quote(InlineText),
    /// A callout: `> [!note] Title`. Its child blocks are the callout body.
    Callout {
        /// The type of the callout.
        callout_type: CalloutType,
        /// Open or closed, for a callout with `+` or `-`. `None` for a callout with no such sign.
        fold_state: Option<ToggleState>,
        /// The text on the first line, after the type. It can be empty.
        title: InlineText,
    },
    /// A horizontal line.
    Divider,
    /// A code block.
    Code {
        /// The text after the opening fence, for example `rust`. It is empty for no language.
        language_name: String,
        /// The code, without the fences.
        code: String,
    },
    /// An image: `![caption](target)`.
    Image {
        /// The caption, which is the alt text of the image.
        caption: String,
        /// The text in the parentheses: a vault path such as `_assets/<name>.png`, or a URL.
        target: String,
    },
    /// A table.
    Table(Table),
    /// Markdown with no Mind block, for example a Heading 5, HTML, or a footnote.
    ///
    /// The value is the exact text of the block in the page file.
    RawMarkdown(String),
}

impl BlockContent {
    /// Returns the type of the block, without its content.
    pub fn kind(&self) -> BlockKind {
        match self {
            Self::Text(_) => BlockKind::Text,
            Self::Heading { level, .. } => BlockKind::Heading(*level),
            Self::BulletedListItem(_) => BlockKind::BulletedListItem,
            Self::NumberedListItem(_) => BlockKind::NumberedListItem,
            Self::ToDo { .. } => BlockKind::ToDo,
            Self::Toggle { .. } => BlockKind::Toggle,
            Self::ToggleHeading { level, .. } => BlockKind::ToggleHeading(*level),
            Self::Quote(_) => BlockKind::Quote,
            Self::Callout { .. } => BlockKind::Callout,
            Self::Divider => BlockKind::Divider,
            Self::Code { .. } => BlockKind::Code,
            Self::Image { .. } => BlockKind::Image,
            Self::Table(_) => BlockKind::Table,
            Self::RawMarkdown(_) => BlockKind::RawMarkdown,
        }
    }
}

/// The type of a block, without its content.
///
/// The `/` menu, the block menu, and the Markdown shortcuts select a block type with this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// A paragraph of text.
    Text,
    /// Heading 1 to Heading 4.
    Heading(HeadingLevel),
    /// One item of a bulleted list.
    BulletedListItem,
    /// One item of a numbered list.
    NumberedListItem,
    /// One to-do item.
    ToDo,
    /// A toggle.
    Toggle,
    /// Toggle heading 1 to toggle heading 4.
    ToggleHeading(HeadingLevel),
    /// A quote.
    Quote,
    /// A callout.
    Callout,
    /// A horizontal line.
    Divider,
    /// A code block.
    Code,
    /// An image.
    Image,
    /// A table.
    Table,
    /// Markdown with no Mind block.
    RawMarkdown,
}

impl BlockKind {
    /// Returns `true` if a block of this type can have child blocks.
    ///
    /// Markdown has a form for child blocks only below a list item, in a quote, and in a callout.
    pub const fn can_have_child_blocks(self) -> bool {
        match self {
            Self::BulletedListItem
            | Self::NumberedListItem
            | Self::ToDo
            | Self::Toggle
            | Self::ToggleHeading(_)
            | Self::Quote
            | Self::Callout => true,
            Self::Text
            | Self::Heading(_)
            | Self::Divider
            | Self::Code
            | Self::Image
            | Self::Table
            | Self::RawMarkdown => false,
        }
    }
}

/// One block of a page, with its child blocks.
///
/// The block does not examine its child blocks. The operations module makes sure that only
/// a block type of [`BlockKind::can_have_child_blocks`] has child blocks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Block {
    key: BlockKey,
    block_id: Option<BlockId>,
    content: BlockContent,
    child_blocks: Vec<Block>,
}

impl Block {
    /// Makes a block with no block ID and no child blocks.
    pub fn new(key: BlockKey, content: BlockContent) -> Self {
        Self {
            key,
            block_id: None,
            content,
            child_blocks: Vec::new(),
        }
    }

    /// Returns the block with the block ID that its page file gives.
    pub fn with_block_id(mut self, block_id: BlockId) -> Self {
        self.block_id = Some(block_id);
        self
    }

    /// Returns the block with these child blocks in the place of its child blocks.
    pub fn with_child_blocks(mut self, child_blocks: Vec<Block>) -> Self {
        self.child_blocks = child_blocks;
        self
    }

    /// Returns the key of the block.
    pub fn key(&self) -> BlockKey {
        self.key
    }

    /// Returns the block ID that the page file gives, if it gives one.
    pub fn block_id(&self) -> Option<&BlockId> {
        self.block_id.as_ref()
    }

    /// Returns the type of the block and its content.
    pub fn content(&self) -> &BlockContent {
        &self.content
    }

    /// Returns the content for a change.
    pub fn content_mut(&mut self) -> &mut BlockContent {
        &mut self.content
    }

    /// Returns the child blocks, in the order of the page.
    pub fn child_blocks(&self) -> &[Block] {
        &self.child_blocks
    }

    /// Returns the child blocks for a change.
    pub fn child_blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.child_blocks
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn key_source_gives_a_different_key_each_time() {
        let block_keys = BlockKeySource::new();
        let keys: HashSet<BlockKey> = (0..1_000).map(|_| block_keys.make_block_key()).collect();
        assert_eq!(keys.len(), 1_000);
    }

    #[test]
    fn key_stays_the_same_as_a_number() {
        let key = BlockKeySource::new().make_block_key();
        assert_eq!(BlockKey::from_number(key.as_number()), key);
    }

    #[test]
    fn heading_level_has_the_numbers_1_to_4() {
        for (index, level) in HeadingLevel::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(level.number()), index + 1);
            assert_eq!(HeadingLevel::from_number(level.number()), Some(level));
        }
        assert_eq!(HeadingLevel::from_number(0), None);
        assert_eq!(HeadingLevel::from_number(5), None);
    }

    #[test]
    fn content_gives_its_block_type_with_the_heading_level() {
        let heading = BlockContent::Heading {
            level: HeadingLevel::Three,
            text: InlineText::from_plain_text("Plan"),
        };
        assert_eq!(heading.kind(), BlockKind::Heading(HeadingLevel::Three));
        let toggle_heading = BlockContent::ToggleHeading {
            level: HeadingLevel::Two,
            state: ToggleState::Open,
            title: InlineText::default(),
        };
        assert_eq!(
            toggle_heading.kind(),
            BlockKind::ToggleHeading(HeadingLevel::Two)
        );
        assert_eq!(BlockContent::Divider.kind(), BlockKind::Divider);
    }

    #[test]
    fn only_list_items_toggles_quotes_and_callouts_can_have_child_blocks() {
        assert!(BlockKind::ToDo.can_have_child_blocks());
        assert!(BlockKind::ToggleHeading(HeadingLevel::One).can_have_child_blocks());
        assert!(BlockKind::Quote.can_have_child_blocks());
        assert!(!BlockKind::Text.can_have_child_blocks());
        assert!(!BlockKind::Heading(HeadingLevel::One).can_have_child_blocks());
        assert!(!BlockKind::Table.can_have_child_blocks());
    }

    #[test]
    fn block_keeps_its_block_id_and_its_child_blocks() {
        let block_keys = BlockKeySource::new();
        let child = Block::new(
            block_keys.make_block_key(),
            BlockContent::Text(InlineText::from_plain_text("Child")),
        );
        let mut parent = Block::new(
            block_keys.make_block_key(),
            BlockContent::BulletedListItem(InlineText::from_plain_text("Parent")),
        )
        .with_block_id(BlockId::new("a1b2"))
        .with_child_blocks(vec![child.clone()]);

        assert_eq!(parent.block_id().map(BlockId::as_str), Some("a1b2"));
        assert_eq!(parent.child_blocks(), [child]);

        *parent.content_mut() = BlockContent::Divider;
        parent.child_blocks_mut().clear();
        assert_eq!(parent.content(), &BlockContent::Divider);
        assert!(parent.child_blocks().is_empty());
    }
}
