//! A page editor in memory, for the tests and the speed bench of the Mac editor.

use std::collections::{HashMap, HashSet};
use std::mem;
use std::ops::Range;

use mind_core::contract::blocks::{Block, BlockContent, BlockKey};
use mind_core::contract::inlines::{InlineMark, InlineMarkKind, InlineMarkRange, InlineText};
use mind_core::contract::operations::{
    BlockPosition, Operation, OperationError, PageChange, UndoGrouping,
};
use mind_core::contract::page_editing::OpenPageEditor;
use mind_core::contract::pages::Page;

/// The position of a block in a page: the index of each parent block from the top level down,
/// and then the index of the block in its list. The path of a block has one index or more.
type BlockPath = Vec<usize>;

/// Why a block goes into or out of a list of blocks. It selects the change that a view gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockTransfer {
    /// The page gets a new block or loses a block.
    InsertOrRemove,
    /// The block goes out of one list and into a different position. The view gets one
    /// [`PageChange::BlockMoved`] when the block goes in.
    Move,
}

/// One change to a page that has an exact opposite.
///
/// An edit gives a position as a path. A path is correct only for the page as it was when
/// the editor made the edit. Thus the editor applies the opposite edits in reverse order.
#[derive(Debug, Clone)]
enum PageEdit {
    /// Puts new content in the place of the content of the block at a path.
    ReplaceBlockContent {
        block_path: BlockPath,
        content: BlockContent,
    },
    /// Puts a new YAML text in the place of the page properties.
    ReplacePropertiesYaml(Option<String>),
    /// Inserts a block. The block gets this path.
    InsertBlock {
        block_path: BlockPath,
        block: Block,
        block_transfer: BlockTransfer,
    },
    /// Removes the block at a path, with its child blocks.
    RemoveBlock {
        block_path: BlockPath,
        block_transfer: BlockTransfer,
    },
    /// Puts a new page in the place of the page.
    ReplacePage(Page),
}

impl PageEdit {
    /// Returns `true` if the edit gives a different path to a block.
    fn changes_block_paths(&self) -> bool {
        match self {
            Self::InsertBlock { .. } | Self::RemoveBlock { .. } | Self::ReplacePage(_) => true,
            Self::ReplaceBlockContent { .. } | Self::ReplacePropertiesYaml(_) => false,
        }
    }
}

/// The result of operations on the page: the edits that take them out again, and the changes.
#[derive(Debug, Default)]
struct AppliedEdits {
    /// The opposite of each applied edit, in the order of the applied edits.
    opposite_edits: Vec<PageEdit>,
    /// The changes for the views.
    changes: Vec<PageChange>,
}

/// A simple implementation of [`OpenPageEditor`] that keeps the page and the undo history in
/// memory.
///
/// Task 2.1 replaces this type with the operations module of `mind-core` (task 1.3).
///
/// The behaviour that the contract does not give:
/// - A text operation or a mark operation examines only its block. A structure operation makes
///   the index of all blocks again. That work is more than the 0.1 ms of the contract.
/// - Inserted text gets each mark that contains the offset or ends at it. A mark that starts at
///   the offset moves.
/// - [`Operation::AddMark`] first removes the marks of the same kind from the range. Then the
///   new mark joins each equal mark that touches its range.
/// - [`Operation::RemoveBlocks`] and [`Operation::MoveBlocks`] use the blocks in page order. A
///   block in a different block of the list goes with that block.
/// - [`PageChange::BlockInserted`], [`PageChange::BlockRemoved`], and [`PageChange::BlockMoved`]
///   name only the top block. Its child blocks go with it and get no change of their own.
/// - [`Operation::ReplacePage`] does not examine the new page.
#[derive(Debug)]
pub struct InMemoryPageEditor {
    page: Page,
    /// The path of each block. Each edit that changes a path makes this index again.
    block_paths: HashMap<BlockKey, BlockPath>,
    /// The undo steps, oldest first. A step is the opposite edits of its operations, in the
    /// order of the operations. Undo applies them from the last to the first.
    undo_steps: Vec<Vec<PageEdit>>,
    /// The steps that undo removed, oldest first, in the same form as the undo steps.
    redo_steps: Vec<Vec<PageEdit>>,
}

impl InMemoryPageEditor {
    /// Makes an editor for a page, with an empty undo history.
    ///
    /// Each block of the page must have a different key.
    pub fn new(page: Page) -> Self {
        let block_paths = index_block_paths(&page);
        Self {
            page,
            block_paths,
            undo_steps: Vec::new(),
            redo_steps: Vec::new(),
        }
    }

    /// Returns the path of a block.
    fn find_block_path(&self, block: BlockKey) -> Result<&BlockPath, OperationError> {
        self.block_paths
            .get(&block)
            .ok_or(OperationError::BlockNotFound(block))
    }

    /// Returns a block of the page.
    fn find_block(&self, block: BlockKey) -> Result<&Block, OperationError> {
        let block_path = self.find_block_path(block)?;
        Ok(find_block_at_path(&self.page, block_path))
    }

    /// Applies one edit and records its opposite. The caller makes the index again if the edit
    /// changes a path.
    fn apply_edit(&mut self, edit: PageEdit, applied: &mut AppliedEdits) {
        let opposite_edit = apply_page_edit(&mut self.page, edit, &mut applied.changes);
        applied.opposite_edits.push(opposite_edit);
    }

    /// Applies edits from the last to the first: the edits of an undo step, of a redo step, or
    /// of operations that failed.
    ///
    /// Returns the opposite edits in the order in which they were applied, and the changes.
    fn apply_edits_in_reverse(&mut self, edits: Vec<PageEdit>) -> AppliedEdits {
        let block_paths_change = edits.iter().any(PageEdit::changes_block_paths);
        let mut applied = AppliedEdits::default();
        for edit in edits.into_iter().rev() {
            self.apply_edit(edit, &mut applied);
        }
        if block_paths_change {
            self.block_paths = index_block_paths(&self.page);
        }
        applied
    }

    /// Applies one operation. After an error, `applied` has the edits that the operation made
    /// before the error.
    fn apply_operation(
        &mut self,
        operation: Operation,
        applied: &mut AppliedEdits,
    ) -> Result<(), OperationError> {
        match operation {
            Operation::InsertText {
                block,
                byte_offset,
                text,
            } => {
                let mut content = self.find_block(block)?.content().clone();
                insert_text_in_content(&mut content, block, byte_offset, &text)?;
                self.put_block_content(block, content, applied)
            }
            Operation::DeleteText { block, byte_range } => {
                let mut content = self.find_block(block)?.content().clone();
                delete_text_in_content(&mut content, block, byte_range)?;
                self.put_block_content(block, content, applied)
            }
            Operation::AddMark {
                block,
                byte_range,
                mark,
            } => {
                let mut content = self.find_block(block)?.content().clone();
                add_mark_in_content(&mut content, block, byte_range, mark)?;
                self.put_block_content(block, content, applied)
            }
            Operation::RemoveMark {
                block,
                byte_range,
                mark_kind,
            } => {
                let mut content = self.find_block(block)?.content().clone();
                remove_mark_in_content(&mut content, block, byte_range, mark_kind)?;
                self.put_block_content(block, content, applied)
            }
            Operation::ReplaceBlockContent { block, content } => {
                let has_child_blocks = !self.find_block(block)?.child_blocks().is_empty();
                if has_child_blocks && !content.kind().can_have_child_blocks() {
                    return Err(OperationError::ChildBlocksNotAllowed(block));
                }
                self.put_block_content(block, content, applied)
            }
            Operation::InsertBlocks { position, blocks } => {
                self.insert_blocks(position, blocks, applied)
            }
            Operation::RemoveBlocks { blocks } => self.remove_blocks(&blocks, applied),
            Operation::MoveBlocks { blocks, position } => {
                self.move_blocks(&blocks, position, applied)
            }
            Operation::ReplacePropertiesYaml { properties_yaml } => {
                self.apply_edit(PageEdit::ReplacePropertiesYaml(properties_yaml), applied);
                Ok(())
            }
            Operation::ReplacePage { page } => {
                self.apply_edit(PageEdit::ReplacePage(page), applied);
                self.block_paths = index_block_paths(&self.page);
                Ok(())
            }
        }
    }

    /// Puts new content in the place of the content of a block.
    fn put_block_content(
        &mut self,
        block: BlockKey,
        content: BlockContent,
        applied: &mut AppliedEdits,
    ) -> Result<(), OperationError> {
        let block_path = self.find_block_path(block)?.clone();
        let edit = PageEdit::ReplaceBlockContent {
            block_path,
            content,
        };
        self.apply_edit(edit, applied);
        Ok(())
    }

    /// Inserts new blocks at a position.
    fn insert_blocks(
        &mut self,
        position: BlockPosition,
        blocks: Vec<Block>,
        applied: &mut AppliedEdits,
    ) -> Result<(), OperationError> {
        let first_block_path = self.find_path_of_position(position)?;
        let mut new_keys = HashSet::new();
        for block in &blocks {
            self.examine_new_block(block, &mut new_keys)?;
        }
        self.insert_blocks_at_path(
            first_block_path,
            blocks,
            BlockTransfer::InsertOrRemove,
            applied,
        );
        Ok(())
    }

    /// Makes sure that a new block and its child blocks have new keys, and that only a block
    /// type with child blocks has child blocks.
    fn examine_new_block(
        &self,
        block: &Block,
        new_keys: &mut HashSet<BlockKey>,
    ) -> Result<(), OperationError> {
        let key = block.key();
        if self.block_paths.contains_key(&key) || !new_keys.insert(key) {
            return Err(OperationError::BlockKeyInUse(key));
        }
        let can_have_child_blocks = block.content().kind().can_have_child_blocks();
        if !can_have_child_blocks && !block.child_blocks().is_empty() {
            return Err(OperationError::ChildBlocksNotAllowed(key));
        }
        for child_block in block.child_blocks() {
            self.examine_new_block(child_block, new_keys)?;
        }
        Ok(())
    }

    /// Inserts blocks in their order. The first block gets `first_block_path`. Then the
    /// function makes the index again.
    fn insert_blocks_at_path(
        &mut self,
        first_block_path: BlockPath,
        blocks: Vec<Block>,
        block_transfer: BlockTransfer,
        applied: &mut AppliedEdits,
    ) {
        let mut block_path = first_block_path;
        for block in blocks {
            let edit = PageEdit::InsertBlock {
                block_path: block_path.clone(),
                block,
                block_transfer,
            };
            self.apply_edit(edit, applied);
            *block_path
                .last_mut()
                .expect("the path of a block has one index or more") += 1;
        }
        self.block_paths = index_block_paths(&self.page);
    }

    /// Removes blocks from the page. Then the function makes the index again.
    fn remove_blocks_at_paths(
        &mut self,
        block_paths_in_page_order: Vec<BlockPath>,
        block_transfer: BlockTransfer,
        applied: &mut AppliedEdits,
    ) {
        let first_new_change = applied.changes.len();
        // The removal of a block changes only the paths of the blocks after it. Thus the last
        // block goes first.
        for block_path in block_paths_in_page_order.into_iter().rev() {
            let edit = PageEdit::RemoveBlock {
                block_path,
                block_transfer,
            };
            self.apply_edit(edit, applied);
        }
        // The changes go to the view in page order.
        applied.changes[first_new_change..].reverse();
        self.block_paths = index_block_paths(&self.page);
    }

    /// Removes blocks, with their child blocks.
    fn remove_blocks(
        &mut self,
        blocks: &[BlockKey],
        applied: &mut AppliedEdits,
    ) -> Result<(), OperationError> {
        let block_paths = self.find_paths_of_top_blocks(blocks)?;
        self.remove_blocks_at_paths(block_paths, BlockTransfer::InsertOrRemove, applied);
        Ok(())
    }

    /// Moves blocks, with their child blocks, to a position in the page without them.
    fn move_blocks(
        &mut self,
        blocks: &[BlockKey],
        position: BlockPosition,
        applied: &mut AppliedEdits,
    ) -> Result<(), OperationError> {
        let block_paths = self.find_paths_of_top_blocks(blocks)?;
        if let Some(parent_block) = position.parent_block() {
            let parent_block_path = self.find_block_path(parent_block)?;
            let moved_block_with_position = block_paths
                .iter()
                .find(|block_path| parent_block_path.starts_with(block_path));
            if let Some(block_path) = moved_block_with_position {
                let moved_block = find_block_at_path(&self.page, block_path).key();
                return Err(OperationError::BlockMovedIntoItself(moved_block));
            }
        }
        let moved_blocks: Vec<Block> = block_paths
            .iter()
            .map(|block_path| find_block_at_path(&self.page, block_path).clone())
            .collect();
        self.remove_blocks_at_paths(block_paths, BlockTransfer::Move, applied);
        let first_block_path = self.find_path_of_position(position)?;
        self.insert_blocks_at_path(first_block_path, moved_blocks, BlockTransfer::Move, applied);
        Ok(())
    }

    /// Returns the paths of blocks in page order, each path one time.
    ///
    /// The result does not have a block that is in a different block of the list, because that
    /// block goes with its parent block.
    fn find_paths_of_top_blocks(
        &self,
        blocks: &[BlockKey],
    ) -> Result<Vec<BlockPath>, OperationError> {
        let mut block_paths = Vec::with_capacity(blocks.len());
        for block in blocks {
            block_paths.push(self.find_block_path(*block)?.clone());
        }
        // The order of two paths is the order of their blocks in the page, and a parent block
        // is immediately before the blocks that it contains.
        block_paths.sort_unstable();
        block_paths.dedup();
        let mut top_block_paths: Vec<BlockPath> = Vec::with_capacity(block_paths.len());
        for block_path in block_paths {
            let is_in_listed_block = top_block_paths
                .last()
                .is_some_and(|top_block_path| block_path.starts_with(top_block_path));
            if !is_in_listed_block {
                top_block_paths.push(block_path);
            }
        }
        Ok(top_block_paths)
    }

    /// Returns the path that a block gets when it goes in at a position.
    fn find_path_of_position(&self, position: BlockPosition) -> Result<BlockPath, OperationError> {
        let (mut block_path, sibling_block_count) = match position.parent_block() {
            None => (BlockPath::new(), self.page.blocks().len()),
            Some(parent_block) => {
                let parent_block_path = self.find_block_path(parent_block)?;
                let parent = find_block_at_path(&self.page, parent_block_path);
                if !parent.content().kind().can_have_child_blocks() {
                    return Err(OperationError::ChildBlocksNotAllowed(parent_block));
                }
                (parent_block_path.clone(), parent.child_blocks().len())
            }
        };
        if position.index() > sibling_block_count {
            return Err(OperationError::PositionNotInPage(position));
        }
        block_path.push(position.index());
        Ok(block_path)
    }

    /// Adds the opposite edits of applied operations to the undo history.
    fn add_undo_edits(&mut self, opposite_edits: Vec<PageEdit>, undo_grouping: UndoGrouping) {
        let last_step = match undo_grouping {
            UndoGrouping::JoinLastStep => self.undo_steps.pop(),
            UndoGrouping::StartNewStep => None,
        };
        let mut step = last_step.unwrap_or_default();
        for opposite_edit in opposite_edits {
            add_edit_to_undo_step(&mut step, opposite_edit);
        }
        self.undo_steps.push(step);
    }
}

impl OpenPageEditor for InMemoryPageEditor {
    fn page(&self) -> &Page {
        &self.page
    }

    fn apply_operations(
        &mut self,
        operations: Vec<Operation>,
        undo_grouping: UndoGrouping,
    ) -> Result<Vec<PageChange>, OperationError> {
        let mut applied = AppliedEdits::default();
        for operation in operations {
            if let Err(error) = self.apply_operation(operation, &mut applied) {
                self.apply_edits_in_reverse(applied.opposite_edits);
                return Err(error);
            }
        }
        if !applied.opposite_edits.is_empty() {
            self.redo_steps.clear();
            self.add_undo_edits(applied.opposite_edits, undo_grouping);
        }
        Ok(applied.changes)
    }

    fn undo_last_step(&mut self) -> Vec<PageChange> {
        let Some(step) = self.undo_steps.pop() else {
            return Vec::new();
        };
        let applied = self.apply_edits_in_reverse(step);
        self.redo_steps.push(applied.opposite_edits);
        applied.changes
    }

    fn redo_last_undone_step(&mut self) -> Vec<PageChange> {
        let Some(step) = self.redo_steps.pop() else {
            return Vec::new();
        };
        let applied = self.apply_edits_in_reverse(step);
        self.undo_steps.push(applied.opposite_edits);
        applied.changes
    }
}

/// Adds an edit to the end of an undo step.
///
/// The step does not keep two content edits of one block in sequence. Undo applies the later
/// edit first, and then the earlier edit replaces its result. Thus only the earlier edit has an
/// effect, and a word of typed letters keeps one copy of the old content.
fn add_edit_to_undo_step(step: &mut Vec<PageEdit>, opposite_edit: PageEdit) {
    if let (
        Some(PageEdit::ReplaceBlockContent {
            block_path: last_block_path,
            ..
        }),
        PageEdit::ReplaceBlockContent { block_path, .. },
    ) = (step.last(), &opposite_edit)
        && last_block_path == block_path
    {
        return;
    }
    step.push(opposite_edit);
}

/// Returns the path of each block of a page. The function examines each block one time.
fn index_block_paths(page: &Page) -> HashMap<BlockKey, BlockPath> {
    let mut block_paths = HashMap::new();
    add_block_paths(page.blocks(), &mut BlockPath::new(), &mut block_paths);
    block_paths
}

/// Adds the paths of `blocks` and of their child blocks to the index.
///
/// `parent_block_path` is the path of the block that contains `blocks`. It is empty for the
/// top level. The function gives it back without a change.
fn add_block_paths(
    blocks: &[Block],
    parent_block_path: &mut BlockPath,
    block_paths: &mut HashMap<BlockKey, BlockPath>,
) {
    for (index, block) in blocks.iter().enumerate() {
        parent_block_path.push(index);
        block_paths.insert(block.key(), parent_block_path.clone());
        add_block_paths(block.child_blocks(), parent_block_path, block_paths);
        parent_block_path.pop();
    }
}

/// Returns the block at a path.
///
/// # Panics
///
/// Panics if the page has no block at the path. Then the index or an undo step is wrong.
fn find_block_at_path<'page>(page: &'page Page, block_path: &[usize]) -> &'page Block {
    let (top_level_index, lower_indexes) = block_path
        .split_first()
        .expect("the path of a block has one index or more");
    let mut block = &page.blocks()[*top_level_index];
    for index in lower_indexes {
        block = &block.child_blocks()[*index];
    }
    block
}

/// Returns the block at a path for a change.
///
/// # Panics
///
/// Panics if the page has no block at the path. Then the index or an undo step is wrong.
fn find_block_at_path_mut<'page>(page: &'page mut Page, block_path: &[usize]) -> &'page mut Block {
    let (top_level_index, lower_indexes) = block_path
        .split_first()
        .expect("the path of a block has one index or more");
    let mut block = &mut page.blocks_mut()[*top_level_index];
    for index in lower_indexes {
        block = &mut block.child_blocks_mut()[*index];
    }
    block
}

/// Returns the list of blocks that contains the position of a path, and the index in that list.
///
/// # Panics
///
/// Panics if the page has no parent block for the path.
fn find_sibling_blocks_mut<'page>(
    page: &'page mut Page,
    block_path: &[usize],
) -> (&'page mut Vec<Block>, usize) {
    let (index, parent_block_path) = block_path
        .split_last()
        .expect("the path of a block has one index or more");
    let sibling_blocks = if parent_block_path.is_empty() {
        page.blocks_mut()
    } else {
        find_block_at_path_mut(page, parent_block_path).child_blocks_mut()
    };
    (sibling_blocks, *index)
}

/// Applies one edit to the page, adds its change to `changes`, and returns the opposite edit.
///
/// The opposite edit, applied to the page as it is after this edit, gives the page before.
fn apply_page_edit(page: &mut Page, edit: PageEdit, changes: &mut Vec<PageChange>) -> PageEdit {
    match edit {
        PageEdit::ReplaceBlockContent {
            block_path,
            content,
        } => {
            let block = find_block_at_path_mut(page, &block_path);
            changes.push(PageChange::BlockContentChanged(block.key()));
            let content_before = mem::replace(block.content_mut(), content);
            PageEdit::ReplaceBlockContent {
                block_path,
                content: content_before,
            }
        }
        PageEdit::ReplacePropertiesYaml(properties_yaml) => {
            let properties_yaml_before = page.properties_yaml().map(str::to_owned);
            page.set_properties_yaml(properties_yaml);
            changes.push(PageChange::PropertiesChanged);
            PageEdit::ReplacePropertiesYaml(properties_yaml_before)
        }
        PageEdit::InsertBlock {
            block_path,
            block,
            block_transfer,
        } => {
            changes.push(match block_transfer {
                BlockTransfer::InsertOrRemove => PageChange::BlockInserted(block.key()),
                BlockTransfer::Move => PageChange::BlockMoved(block.key()),
            });
            let (sibling_blocks, index) = find_sibling_blocks_mut(page, &block_path);
            sibling_blocks.insert(index, block);
            PageEdit::RemoveBlock {
                block_path,
                block_transfer,
            }
        }
        PageEdit::RemoveBlock {
            block_path,
            block_transfer,
        } => {
            let (sibling_blocks, index) = find_sibling_blocks_mut(page, &block_path);
            let block = sibling_blocks.remove(index);
            if block_transfer == BlockTransfer::InsertOrRemove {
                changes.push(PageChange::BlockRemoved(block.key()));
            }
            PageEdit::InsertBlock {
                block_path,
                block,
                block_transfer,
            }
        }
        PageEdit::ReplacePage(new_page) => {
            changes.push(PageChange::PageReplaced);
            PageEdit::ReplacePage(mem::replace(page, new_page))
        }
    }
}

/// The text of a block for a change: an inline text with marks, or a text with no marks.
#[derive(Debug)]
enum EditableBlockText<'content> {
    /// The inline text of a block.
    Inline(&'content mut InlineText),
    /// The code, the caption, or the raw Markdown of a block.
    Plain(&'content mut String),
}

/// Returns the text of a block for a change, or `None` for a divider and a table.
fn find_editable_block_text(content: &mut BlockContent) -> Option<EditableBlockText<'_>> {
    match content {
        BlockContent::Text(text)
        | BlockContent::Heading { text, .. }
        | BlockContent::BulletedListItem(text)
        | BlockContent::NumberedListItem(text)
        | BlockContent::ToDo { text, .. }
        | BlockContent::Quote(text) => Some(EditableBlockText::Inline(text)),
        BlockContent::Toggle { title, .. }
        | BlockContent::ToggleHeading { title, .. }
        | BlockContent::Callout { title, .. } => Some(EditableBlockText::Inline(title)),
        BlockContent::Code { code, .. } => Some(EditableBlockText::Plain(code)),
        BlockContent::Image { caption, .. } => Some(EditableBlockText::Plain(caption)),
        BlockContent::RawMarkdown(markdown) => Some(EditableBlockText::Plain(markdown)),
        BlockContent::Divider | BlockContent::Table(_) => None,
    }
}

/// Returns the inline text of a block for a change of its marks.
fn find_inline_text_mut(
    content: &mut BlockContent,
    block: BlockKey,
) -> Result<&mut InlineText, OperationError> {
    match find_editable_block_text(content) {
        Some(EditableBlockText::Inline(inline_text)) => Ok(inline_text),
        Some(EditableBlockText::Plain(_)) | None => {
            Err(OperationError::BlockHasNoInlineText(block))
        }
    }
}

/// Makes sure that a range starts and ends between two characters of the text of a block.
fn examine_text_range(
    text: &str,
    block: BlockKey,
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

/// Puts a changed text and changed mark ranges in the place of an inline text.
///
/// `change_mark_range` returns the two parts of one mark range that stay. An empty part goes
/// out. The marks keep their order.
fn replace_inline_text(
    inline_text: &mut InlineText,
    text: String,
    mark_ranges: Vec<InlineMarkRange>,
    change_mark_range: impl Fn(&InlineMarkRange) -> [Range<usize>; 2],
) {
    let mut changed_mark_ranges = Vec::with_capacity(mark_ranges.len());
    for mark_range in mark_ranges {
        for byte_range in change_mark_range(&mark_range) {
            if !byte_range.is_empty() {
                let mark = mark_range.mark().clone();
                changed_mark_ranges.push(InlineMarkRange::new(byte_range, mark));
            }
        }
    }
    *inline_text = InlineText::new(text, changed_mark_ranges)
        .expect("each changed mark range is a range of characters in the changed text");
}

/// Inserts text in the text of a block. See [`Operation::InsertText`].
fn insert_text_in_content(
    content: &mut BlockContent,
    block: BlockKey,
    byte_offset: usize,
    inserted_text: &str,
) -> Result<(), OperationError> {
    let block_text =
        find_editable_block_text(content).ok_or(OperationError::BlockHasNoText(block))?;
    match block_text {
        EditableBlockText::Plain(text) => {
            examine_text_range(text, block, &(byte_offset..byte_offset))?;
            text.insert_str(byte_offset, inserted_text);
        }
        EditableBlockText::Inline(inline_text) => {
            examine_text_range(inline_text.text(), block, &(byte_offset..byte_offset))?;
            let (mut text, mark_ranges) = mem::take(inline_text).into_text_and_mark_ranges();
            text.insert_str(byte_offset, inserted_text);
            let inserted_length = inserted_text.len();
            replace_inline_text(inline_text, text, mark_ranges, |mark_range| {
                // A mark that starts at the offset moves. A mark that ends at the offset or
                // contains it becomes longer.
                let move_offset = |offset: usize| {
                    if byte_offset <= offset {
                        offset + inserted_length
                    } else {
                        offset
                    }
                };
                let mark_byte_range = mark_range.byte_range();
                let start = move_offset(mark_byte_range.start);
                let end = move_offset(mark_byte_range.end);
                [start..end, 0..0]
            });
        }
    }
    Ok(())
}

/// Deletes a range of the text of a block. See [`Operation::DeleteText`].
fn delete_text_in_content(
    content: &mut BlockContent,
    block: BlockKey,
    deleted_byte_range: Range<usize>,
) -> Result<(), OperationError> {
    let block_text =
        find_editable_block_text(content).ok_or(OperationError::BlockHasNoText(block))?;
    match block_text {
        EditableBlockText::Plain(text) => {
            examine_text_range(text, block, &deleted_byte_range)?;
            text.replace_range(deleted_byte_range, "");
        }
        EditableBlockText::Inline(inline_text) => {
            examine_text_range(inline_text.text(), block, &deleted_byte_range)?;
            let (mut text, mark_ranges) = mem::take(inline_text).into_text_and_mark_ranges();
            text.replace_range(deleted_byte_range.clone(), "");
            let deleted_length = deleted_byte_range.len();
            replace_inline_text(inline_text, text, mark_ranges, |mark_range| {
                let move_offset = |offset: usize| {
                    if offset <= deleted_byte_range.start {
                        offset
                    } else if offset >= deleted_byte_range.end {
                        offset - deleted_length
                    } else {
                        deleted_byte_range.start
                    }
                };
                let mark_byte_range = mark_range.byte_range();
                let start = move_offset(mark_byte_range.start);
                let end = move_offset(mark_byte_range.end);
                [start..end, 0..0]
            });
        }
    }
    Ok(())
}

/// Returns the parts of a mark range that are before and after a removed range.
fn cut_range_out(mark_byte_range: Range<usize>, removed: &Range<usize>) -> [Range<usize>; 2] {
    let part_before = mark_byte_range.start..mark_byte_range.end.min(removed.start);
    let part_after = mark_byte_range.start.max(removed.end)..mark_byte_range.end;
    [part_before, part_after]
}

/// Removes each mark of one kind from a range of an inline text. An empty range changes nothing.
fn remove_mark_kind_from_range(
    inline_text: &mut InlineText,
    removed_byte_range: &Range<usize>,
    mark_kind: InlineMarkKind,
) {
    if removed_byte_range.is_empty() {
        return;
    }
    let (text, mark_ranges) = mem::take(inline_text).into_text_and_mark_ranges();
    replace_inline_text(inline_text, text, mark_ranges, |mark_range| {
        if mark_range.mark().kind() == mark_kind {
            cut_range_out(mark_range.byte_range(), removed_byte_range)
        } else {
            [mark_range.byte_range(), 0..0]
        }
    });
}

/// Adds a mark to a range of the inline text of a block. See [`Operation::AddMark`].
///
/// The function first removes the marks of the same kind from the range. Thus a range has, for
/// example, only one link. Then the new mark joins each equal mark that touches its range.
/// An empty range gets no mark.
fn add_mark_in_content(
    content: &mut BlockContent,
    block: BlockKey,
    byte_range: Range<usize>,
    mark: InlineMark,
) -> Result<(), OperationError> {
    let inline_text = find_inline_text_mut(content, block)?;
    examine_text_range(inline_text.text(), block, &byte_range)?;
    if byte_range.is_empty() {
        return Ok(());
    }
    remove_mark_kind_from_range(inline_text, &byte_range, mark.kind());
    let (text, mark_ranges) = mem::take(inline_text).into_text_and_mark_ranges();
    let mut joined_byte_range = byte_range;
    let mut kept_mark_ranges = Vec::with_capacity(mark_ranges.len() + 1);
    for mark_range in mark_ranges {
        let other_byte_range = mark_range.byte_range();
        let touches_new_mark = other_byte_range.end == joined_byte_range.start
            || other_byte_range.start == joined_byte_range.end;
        if touches_new_mark && *mark_range.mark() == mark {
            joined_byte_range = joined_byte_range.start.min(other_byte_range.start)
                ..joined_byte_range.end.max(other_byte_range.end);
        } else {
            kept_mark_ranges.push(mark_range);
        }
    }
    kept_mark_ranges.push(InlineMarkRange::new(joined_byte_range, mark));
    *inline_text = InlineText::new(text, kept_mark_ranges)
        .expect("the joined mark range is a range of characters in the text");
    Ok(())
}

/// Removes each mark of one kind from a range of the inline text of a block. See
/// [`Operation::RemoveMark`].
fn remove_mark_in_content(
    content: &mut BlockContent,
    block: BlockKey,
    byte_range: Range<usize>,
    mark_kind: InlineMarkKind,
) -> Result<(), OperationError> {
    let inline_text = find_inline_text_mut(content, block)?;
    examine_text_range(inline_text.text(), block, &byte_range)?;
    remove_mark_kind_from_range(inline_text, &byte_range, mark_kind);
    Ok(())
}
