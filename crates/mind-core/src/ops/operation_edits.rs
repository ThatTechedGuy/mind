//! The check of each operation, and the page edits that the operation makes.

use std::collections::HashSet;
use std::ops::Range;

use crate::contract::blocks::{Block, BlockContent, BlockKey};
use crate::contract::inlines::InlineMarkRange;
use crate::contract::operations::{BlockPosition, Operation, OperationError};
use crate::contract::pages::Page;

use super::block_positions::{self, BlockPositions};
use super::inline_mark_ranges;
use super::page_edits::{self, AppliedEdits, BlockText, PageEdit};

const MOVED_BLOCK_IS_IN_PAGE: &str = "the check found each moved block in the page";

/// Checks an operation and applies its edits to the page.
///
/// An operation that changes nothing makes no edit.
///
/// # Errors
///
/// Returns the error if the operation does not apply. Then the operation made no edit.
pub(super) fn apply_operation(
    operation: Operation,
    page: &mut Page,
    block_positions: &mut BlockPositions,
    applied: &mut AppliedEdits,
) -> Result<(), OperationError> {
    let edit = match operation {
        Operation::InsertText {
            block,
            byte_offset,
            text,
        } => make_insert_text_edit(page, block_positions, block, byte_offset, text)?,
        Operation::DeleteText { block, byte_range } => {
            make_delete_text_edit(page, block_positions, block, byte_range)?
        }
        Operation::AddMark {
            block,
            byte_range,
            mark,
        } => make_mark_edit(page, block_positions, block, &byte_range, |mark_ranges| {
            inline_mark_ranges::add_mark_to_range(mark_ranges, &byte_range, mark)
        })?,
        Operation::RemoveMark {
            block,
            byte_range,
            mark_kind,
        } => make_mark_edit(page, block_positions, block, &byte_range, |mark_ranges| {
            inline_mark_ranges::remove_mark_kind_from_range(mark_ranges, &byte_range, mark_kind)
        })?,
        Operation::ReplaceBlockContent { block, content } => {
            make_replace_content_edit(page, block_positions, block, content)?
        }
        Operation::InsertBlocks { position, blocks } => {
            make_insert_blocks_edit(page, block_positions, position, blocks)?
        }
        Operation::RemoveBlocks { blocks } => {
            return remove_blocks(&blocks, page, block_positions, applied);
        }
        Operation::MoveBlocks { blocks, position } => {
            return move_blocks(&blocks, position, page, block_positions, applied);
        }
        Operation::ReplacePropertiesYaml { properties_yaml } => {
            let is_same = page.properties_yaml() == properties_yaml.as_deref();
            (!is_same).then_some(PageEdit::ReplacePropertiesYaml { properties_yaml })
        }
        Operation::ReplacePage { page: new_page } => {
            check_new_blocks(
                new_page.blocks(),
                &BlockPositions::default(),
                &mut HashSet::new(),
            )?;
            (*page != new_page).then_some(PageEdit::ReplacePage { page: new_page })
        }
    };
    if let Some(edit) = edit {
        edit.apply(page, block_positions, applied);
    }
    Ok(())
}

/// Returns the edit that inserts `text` at `byte_offset` of the text of a block.
fn make_insert_text_edit(
    page: &mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
    byte_offset: usize,
    text: String,
) -> Result<Option<PageEdit>, OperationError> {
    let block_text = find_text_of_block(page, block_positions, block)?;
    let byte_range = byte_offset..byte_offset;
    check_text_range(block, block_text.as_str(), &byte_range)?;
    if text.is_empty() {
        return Ok(None);
    }
    let mark_ranges = block_text
        .mark_ranges()
        .map(|mark_ranges| {
            inline_mark_ranges::lengthen_for_inserted_text(mark_ranges, byte_offset, text.len())
        })
        .unwrap_or_default();
    Ok(Some(PageEdit::ReplaceText {
        block,
        byte_range,
        text,
        mark_ranges,
    }))
}

/// Returns the edit that deletes `byte_range` of the text of a block.
fn make_delete_text_edit(
    page: &mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
    byte_range: Range<usize>,
) -> Result<Option<PageEdit>, OperationError> {
    let block_text = find_text_of_block(page, block_positions, block)?;
    check_text_range(block, block_text.as_str(), &byte_range)?;
    if byte_range.is_empty() {
        return Ok(None);
    }
    let mark_ranges = block_text
        .mark_ranges()
        .map(|mark_ranges| inline_mark_ranges::shorten_for_deleted_text(mark_ranges, &byte_range))
        .unwrap_or_default();
    Ok(Some(PageEdit::ReplaceText {
        block,
        byte_range,
        text: String::new(),
        mark_ranges,
    }))
}

/// Returns the edit that gives the inline text of a block the marks of `change_marks`.
fn make_mark_edit(
    page: &mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
    byte_range: &Range<usize>,
    change_marks: impl FnOnce(&[InlineMarkRange]) -> Vec<InlineMarkRange>,
) -> Result<Option<PageEdit>, OperationError> {
    let found_block = page_edits::find_block_mut(page, block_positions, block)
        .ok_or(OperationError::BlockNotFound(block))?;
    // A divider and a table also have no inline text, thus they give the same error.
    let Some(BlockText::Inline(inline_text)) =
        page_edits::find_block_text(found_block.content_mut())
    else {
        return Err(OperationError::BlockHasNoInlineText(block));
    };
    check_text_range(block, inline_text.text(), byte_range)?;
    let mark_ranges = change_marks(inline_text.mark_ranges());
    if mark_ranges == inline_text.mark_ranges() {
        return Ok(None);
    }
    // An empty range at the start replaces no text. Thus only the marks change.
    Ok(Some(PageEdit::ReplaceText {
        block,
        byte_range: 0..0,
        text: String::new(),
        mark_ranges,
    }))
}

/// Returns the edit that puts `content` in the place of the content of a block.
fn make_replace_content_edit(
    page: &mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
    content: BlockContent,
) -> Result<Option<PageEdit>, OperationError> {
    let found_block = page_edits::find_block_mut(page, block_positions, block)
        .ok_or(OperationError::BlockNotFound(block))?;
    let has_child_blocks = !found_block.child_blocks().is_empty();
    if has_child_blocks && !content.kind().can_have_child_blocks() {
        return Err(OperationError::ChildBlocksNotAllowed(block));
    }
    if *found_block.content() == content {
        return Ok(None);
    }
    Ok(Some(PageEdit::ReplaceBlockContent { block, content }))
}

/// Returns the edit that inserts `blocks` at `position`.
fn make_insert_blocks_edit(
    page: &mut Page,
    block_positions: &mut BlockPositions,
    position: BlockPosition,
    blocks: Vec<Block>,
) -> Result<Option<PageEdit>, OperationError> {
    let block_list = find_list_for_new_blocks(page, block_positions, position.parent_block())?;
    if position.index() > block_list.len() {
        return Err(OperationError::PositionNotInPage(position));
    }
    check_new_blocks(&blocks, block_positions, &mut HashSet::new())?;
    if blocks.is_empty() {
        return Ok(None);
    }
    Ok(Some(PageEdit::InsertBlocks { position, blocks }))
}

/// Removes each block of `blocks`, with its child blocks. Each block is one edit.
fn remove_blocks(
    blocks: &[BlockKey],
    page: &mut Page,
    block_positions: &mut BlockPositions,
    applied: &mut AppliedEdits,
) -> Result<(), OperationError> {
    check_blocks_in_page(blocks, block_positions)?;
    for &block in blocks {
        // The page does not have the block now when an earlier block of the list contained it.
        let Some(position) = block_positions.find_position(page, block) else {
            continue;
        };
        let edit = PageEdit::RemoveBlocks {
            position,
            block_count: 1,
        };
        edit.apply(page, block_positions, applied);
    }
    Ok(())
}

/// Moves `blocks` to `position`, in their order in the page. Each block is one edit.
///
/// A block in a different moved block moves with that block, thus it makes no edit.
fn move_blocks(
    blocks: &[BlockKey],
    position: BlockPosition,
    page: &mut Page,
    block_positions: &mut BlockPositions,
    applied: &mut AppliedEdits,
) -> Result<(), OperationError> {
    check_blocks_in_page(blocks, block_positions)?;
    let moved_blocks: HashSet<BlockKey> = blocks.iter().copied().collect();
    let target_parent = position.parent_block();
    if let Some(moving_block) = target_parent
        .and_then(|parent| find_block_or_ancestor_in(parent, &moved_blocks, block_positions))
    {
        return Err(OperationError::BlockMovedIntoItself(moving_block));
    }
    let target_list = find_list_for_new_blocks(page, block_positions, target_parent)?;
    let mut previous_block = find_block_before_position(target_list, &moved_blocks, position)?;

    let mut outermost_blocks: Vec<(Vec<usize>, BlockKey)> = Vec::new();
    for &block in &moved_blocks {
        let ancestor_moves = block_positions
            .parent_block(block)
            .and_then(|parent| find_block_or_ancestor_in(parent, &moved_blocks, block_positions))
            .is_some();
        if !ancestor_moves {
            let index_path = block_positions
                .find_index_path(page, block)
                .expect(MOVED_BLOCK_IS_IN_PAGE);
            outermost_blocks.push((index_path, block));
        }
    }
    // The order of the index paths is the order of the blocks in the page.
    outermost_blocks.sort_unstable();

    for (_, block) in outermost_blocks {
        let from = block_positions
            .find_position(page, block)
            .expect(MOVED_BLOCK_IS_IN_PAGE);
        let to_index = match previous_block {
            None => 0,
            Some(previous) => {
                let previous_index = block_positions
                    .find_position(page, previous)
                    .expect("the block before the position is in the page")
                    .index();
                // The index of `to` is in the list without the block.
                let block_is_before_previous =
                    from.parent_block() == target_parent && from.index() < previous_index;
                previous_index + 1 - usize::from(block_is_before_previous)
            }
        };
        let to = block_positions::position_in_list(target_parent, to_index);
        if from != to {
            PageEdit::MoveBlock { from, to }.apply(page, block_positions, applied);
        }
        previous_block = Some(block);
    }
    Ok(())
}

/// Returns the text of a block.
fn find_text_of_block<'page>(
    page: &'page mut Page,
    block_positions: &mut BlockPositions,
    block: BlockKey,
) -> Result<BlockText<'page>, OperationError> {
    let found_block = page_edits::find_block_mut(page, block_positions, block)
        .ok_or(OperationError::BlockNotFound(block))?;
    page_edits::find_block_text(found_block.content_mut())
        .ok_or(OperationError::BlockHasNoText(block))
}

/// Makes sure that `byte_range` starts and ends between two characters of `text`.
fn check_text_range(
    block: BlockKey,
    text: &str,
    byte_range: &Range<usize>,
) -> Result<(), OperationError> {
    let is_range_of_characters = byte_range.start <= byte_range.end
        && text.is_char_boundary(byte_range.start)
        && text.is_char_boundary(byte_range.end);
    if is_range_of_characters {
        Ok(())
    } else {
        Err(OperationError::TextRangeNotInBlock {
            block,
            byte_range: byte_range.clone(),
        })
    }
}

/// Returns the list that gets new blocks: the child blocks of `parent_block`, or the top level.
fn find_list_for_new_blocks<'page>(
    page: &'page mut Page,
    block_positions: &mut BlockPositions,
    parent_block: Option<BlockKey>,
) -> Result<&'page [Block], OperationError> {
    let Some(parent) = parent_block else {
        return Ok(page.blocks());
    };
    let found_parent: &Block = page_edits::find_block_mut(page, block_positions, parent)
        .ok_or(OperationError::BlockNotFound(parent))?;
    if !found_parent.content().kind().can_have_child_blocks() {
        return Err(OperationError::ChildBlocksNotAllowed(parent));
    }
    Ok(found_parent.child_blocks())
}

/// Makes sure that the page has each block of `blocks`.
fn check_blocks_in_page(
    blocks: &[BlockKey],
    block_positions: &BlockPositions,
) -> Result<(), OperationError> {
    match blocks
        .iter()
        .find(|&&block| !block_positions.contains_block(block))
    {
        Some(&missing_block) => Err(OperationError::BlockNotFound(missing_block)),
        None => Ok(()),
    }
}

/// Makes sure that each key of the new blocks and of their child blocks is new and is there
/// one time, and that only a block type that can have child blocks has them.
fn check_new_blocks(
    blocks: &[Block],
    block_positions: &BlockPositions,
    new_keys: &mut HashSet<BlockKey>,
) -> Result<(), OperationError> {
    for block in blocks {
        let key = block.key();
        if block_positions.contains_block(key) || !new_keys.insert(key) {
            return Err(OperationError::BlockKeyInUse(key));
        }
        let has_child_blocks = !block.child_blocks().is_empty();
        if has_child_blocks && !block.content().kind().can_have_child_blocks() {
            return Err(OperationError::ChildBlocksNotAllowed(key));
        }
        check_new_blocks(block.child_blocks(), block_positions, new_keys)?;
    }
    Ok(())
}

/// Returns the block of `moved_blocks` that is `block` or that contains it at some depth.
fn find_block_or_ancestor_in(
    block: BlockKey,
    moved_blocks: &HashSet<BlockKey>,
    block_positions: &BlockPositions,
) -> Option<BlockKey> {
    let mut current_block = Some(block);
    while let Some(key) = current_block {
        if moved_blocks.contains(&key) {
            return Some(key);
        }
        current_block = block_positions.parent_block(key);
    }
    None
}

/// Returns the block before `position` in the list without the moved blocks.
///
/// Returns `None` for the first position of the list.
fn find_block_before_position(
    target_list: &[Block],
    moved_blocks: &HashSet<BlockKey>,
    position: BlockPosition,
) -> Result<Option<BlockKey>, OperationError> {
    let Some(index_before) = position.index().checked_sub(1) else {
        return Ok(None);
    };
    target_list
        .iter()
        .map(Block::key)
        .filter(|key| !moved_blocks.contains(key))
        .nth(index_before)
        .map(Some)
        .ok_or(OperationError::PositionNotInPage(position))
}
