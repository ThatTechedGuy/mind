//! The edits of an open page. Each edit returns the edit that removes its effect.

use std::mem;
use std::ops::Range;

use crate::contract::blocks::{Block, BlockContent, BlockKey};
use crate::contract::inlines::{InlineMarkRange, InlineText};
use crate::contract::operations::{BlockPosition, PageChange};
use crate::contract::pages::Page;

use super::block_positions::BlockPositions;

const EDIT_NAMES_BLOCK_OF_PAGE: &str = "an edit names only blocks of the page";

/// One change to a page that the operations module examined before.
///
/// An operation becomes one edit or more. The undo history keeps the reverse edits.
#[derive(Debug, Clone)]
pub(super) enum PageEdit {
    /// Puts `text` in the place of `byte_range` of the text of a block.
    ReplaceText {
        block: BlockKey,
        byte_range: Range<usize>,
        text: String,
        /// All mark ranges of the new text. A text with no inline marks ignores them.
        mark_ranges: Vec<InlineMarkRange>,
    },
    /// Puts `content` in the place of the content of a block.
    ReplaceBlockContent {
        block: BlockKey,
        content: BlockContent,
    },
    /// Inserts blocks at a position.
    InsertBlocks {
        position: BlockPosition,
        blocks: Vec<Block>,
    },
    /// Removes `block_count` blocks. The first block is at `position`.
    RemoveBlocks {
        position: BlockPosition,
        block_count: usize,
    },
    /// Moves one block from `from` to `to`.
    MoveBlock {
        from: BlockPosition,
        /// The new position, in the page without the block.
        to: BlockPosition,
    },
    /// Puts a YAML text in the place of the page properties.
    ReplacePropertiesYaml { properties_yaml: Option<String> },
    /// Puts a page in the place of the full page.
    ReplacePage { page: Page },
}

impl PageEdit {
    /// Applies the edit and adds its reverse edit and its changes to `applied`.
    ///
    /// # Panics
    ///
    /// Panics if the edit does not apply to the page. The operations module prevents this.
    pub(super) fn apply(
        self,
        page: &mut Page,
        block_positions: &mut BlockPositions,
        applied: &mut AppliedEdits,
    ) {
        let changes = &mut applied.changes;
        let reverse_edit = match self {
            Self::ReplaceText {
                block,
                byte_range,
                text,
                mark_ranges,
            } => {
                let new_byte_range = byte_range.start..byte_range.start + text.len();
                let found_block =
                    find_block_mut(page, block_positions, block).expect(EDIT_NAMES_BLOCK_OF_PAGE);
                let block_text = find_block_text(found_block.content_mut())
                    .expect("a text edit names only a block with text");
                let (old_text, old_mark_ranges) = match block_text {
                    BlockText::Inline(inline_text) => {
                        let (mut text_of_block, old_mark_ranges) =
                            mem::take(inline_text).into_text_and_mark_ranges();
                        let old_text = replace_text_range(&mut text_of_block, byte_range, &text);
                        *inline_text = InlineText::new(text_of_block, mark_ranges)
                            .expect("a text edit gives mark ranges of the new text");
                        (old_text, old_mark_ranges)
                    }
                    BlockText::Plain(text_of_block) => (
                        replace_text_range(text_of_block, byte_range, &text),
                        Vec::new(),
                    ),
                };
                changes.push(PageChange::BlockContentChanged(block));
                Self::ReplaceText {
                    block,
                    byte_range: new_byte_range,
                    text: old_text,
                    mark_ranges: old_mark_ranges,
                }
            }
            Self::ReplaceBlockContent { block, content } => {
                let found_block =
                    find_block_mut(page, block_positions, block).expect(EDIT_NAMES_BLOCK_OF_PAGE);
                let old_content = mem::replace(found_block.content_mut(), content);
                changes.push(PageChange::BlockContentChanged(block));
                Self::ReplaceBlockContent {
                    block,
                    content: old_content,
                }
            }
            Self::InsertBlocks { position, blocks } => {
                let block_count = blocks.len();
                block_positions.add_blocks(position, &blocks);
                push_change_of_each_block(changes, &blocks, PageChange::BlockInserted);
                let index = position.index();
                find_block_list(page, block_positions, position.parent_block())
                    .splice(index..index, blocks);
                Self::RemoveBlocks {
                    position,
                    block_count,
                }
            }
            Self::RemoveBlocks {
                position,
                block_count,
            } => {
                let index = position.index();
                let blocks: Vec<Block> =
                    find_block_list(page, block_positions, position.parent_block())
                        .drain(index..index + block_count)
                        .collect();
                block_positions.remove_blocks(&blocks);
                push_change_of_each_block(changes, &blocks, PageChange::BlockRemoved);
                Self::InsertBlocks { position, blocks }
            }
            Self::MoveBlock { from, to } => {
                let block = find_block_list(page, block_positions, from.parent_block())
                    .remove(from.index());
                block_positions.set_positions(to, std::slice::from_ref(&block));
                changes.push(PageChange::BlockMoved(block.key()));
                find_block_list(page, block_positions, to.parent_block()).insert(to.index(), block);
                Self::MoveBlock { from: to, to: from }
            }
            Self::ReplacePropertiesYaml { properties_yaml } => {
                let old_properties_yaml = page.properties_yaml().map(str::to_owned);
                page.set_properties_yaml(properties_yaml);
                changes.push(PageChange::PropertiesChanged);
                Self::ReplacePropertiesYaml {
                    properties_yaml: old_properties_yaml,
                }
            }
            Self::ReplacePage { page: new_page } => {
                let old_page = mem::replace(page, new_page);
                *block_positions = BlockPositions::from_page(page);
                changes.push(PageChange::PageReplaced);
                Self::ReplacePage { page: old_page }
            }
        };
        applied.reverse_edits.push(reverse_edit);
    }
}

/// The edits that one apply step made: their reverse edits and the changes that they caused.
#[derive(Debug, Default)]
pub(super) struct AppliedEdits {
    /// The reverse edit of each edit, in the order of the edits. Apply them in reverse order.
    pub(super) reverse_edits: Vec<PageEdit>,
    /// The changes, in the order of the edits.
    pub(super) changes: Vec<PageChange>,
}

/// The text of a block: its inline text, or its code, its caption, or its raw Markdown.
#[derive(Debug)]
pub(super) enum BlockText<'block> {
    /// A text that can have inline marks.
    Inline(&'block mut InlineText),
    /// A text that cannot have inline marks.
    Plain(&'block mut String),
}

impl BlockText<'_> {
    /// Returns the text without the marks.
    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Inline(inline_text) => inline_text.text(),
            Self::Plain(text) => text,
        }
    }

    /// Returns the mark ranges of an inline text, and `None` for each other text.
    pub(super) fn mark_ranges(&self) -> Option<&[InlineMarkRange]> {
        match self {
            Self::Inline(inline_text) => Some(inline_text.mark_ranges()),
            Self::Plain(_) => None,
        }
    }
}

/// Returns the text of a block content. A divider and a table have no text.
pub(super) fn find_block_text(content: &mut BlockContent) -> Option<BlockText<'_>> {
    match content {
        BlockContent::Text(text)
        | BlockContent::Heading { text, .. }
        | BlockContent::BulletedListItem(text)
        | BlockContent::NumberedListItem(text)
        | BlockContent::ToDo { text, .. }
        | BlockContent::Toggle { title: text, .. }
        | BlockContent::ToggleHeading { title: text, .. }
        | BlockContent::Quote(text)
        | BlockContent::Callout { title: text, .. } => Some(BlockText::Inline(text)),
        BlockContent::Code { code: text, .. }
        | BlockContent::Image { caption: text, .. }
        | BlockContent::RawMarkdown(text) => Some(BlockText::Plain(text)),
        BlockContent::Divider | BlockContent::Table(_) => None,
    }
}

/// Returns the block with this key, at each depth of the page, through the index.
pub(super) fn find_block_mut<'page>(
    page: &'page mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
) -> Option<&'page mut Block> {
    let index_path = block_positions.find_index_path(page, block)?;
    let (&index, parent_index_path) = index_path.split_last()?;
    let mut block_list = page.blocks_mut();
    for &parent_index in parent_index_path {
        block_list = block_list[parent_index].child_blocks_mut();
    }
    Some(&mut block_list[index])
}

/// Returns the child blocks of `parent_block`, or the top-level blocks for `None`.
fn find_block_list<'page>(
    page: &'page mut Page,
    block_positions: &mut BlockPositions,
    parent_block: Option<BlockKey>,
) -> &'page mut Vec<Block> {
    match parent_block {
        Some(parent) => find_block_mut(page, block_positions, parent)
            .expect(EDIT_NAMES_BLOCK_OF_PAGE)
            .child_blocks_mut(),
        None => page.blocks_mut(),
    }
}

/// Puts `text` in the place of `byte_range` and returns the text that was there.
fn replace_text_range(text_of_block: &mut String, byte_range: Range<usize>, text: &str) -> String {
    let old_text = text_of_block[byte_range.clone()].to_owned();
    text_of_block.replace_range(byte_range, text);
    old_text
}

/// Adds one change for each block and each child block, with a block before its child blocks.
fn push_change_of_each_block(
    changes: &mut Vec<PageChange>,
    blocks: &[Block],
    make_change: fn(BlockKey) -> PageChange,
) {
    for block in blocks {
        changes.push(make_change(block.key()));
        push_change_of_each_block(changes, block.child_blocks(), make_change);
    }
}
