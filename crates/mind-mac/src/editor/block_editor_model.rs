//! The editor model with no UI: the open page, its rows, the selection, and the marked text.
//!
//! The view gives the model the keys and the clicks as plain requests. The model changes the
//! page only through [`OpenPageEditor`]. Thus the model work for one key is one operation on one
//! block, and the rows of the other blocks do not change.
//!
//! In task 1.11, a selection stays in one block. Task 2.1 adds the selection of more blocks, and
//! the rules for Enter and Backspace at the edge of a block.

use std::ops::Range;

use mind_core::contract::blocks::BlockKey;
use mind_core::contract::operations::{Operation, OperationError, UndoGrouping};
use mind_core::contract::page_editing::OpenPageEditor;
use mind_core::contract::pages::Page;

use crate::editor::block_rows::{BlockRows, ChangedRows};
use crate::editor::block_text;
use crate::editor::caret_movement;
use crate::editor::text_selection::TextSelection;

/// One step of the caret along the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaretStep {
    /// To the previous character. At the start of a block, to the end of the previous block.
    PreviousCharacter,
    /// To the next character. At the end of a block, to the start of the next block.
    NextCharacter,
    /// To the start of the word before the caret (Option+Left).
    PreviousWord,
    /// To the end of the word after the caret (Option+Right).
    NextWord,
    /// To the start of the text of the block.
    BlockStart,
    /// To the end of the text of the block.
    BlockEnd,
}

/// What a caret movement does with the anchor of the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionChange {
    /// The anchor goes with the head. The result is a caret.
    MoveCaret,
    /// The anchor stays. The selection becomes longer or shorter (Shift).
    ExtendSelection,
}

/// The size of the text that one deletion key removes when the selection is a caret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeletionUnit {
    /// One character (Backspace, Delete).
    Character,
    /// One word (Option+Backspace, Option+Delete).
    Word,
}

/// The kind of the last change of text. The next change of the same kind joins its undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TextEditKind {
    Typing,
    BackwardDeletion,
    ForwardDeletion,
    Composition,
}

/// The editor model of one open page.
///
/// The model keeps the selection in the text of one block. Each byte offset is on a character
/// boundary of the text of that block. The marked text of an input method is always in the
/// block of the selection.
#[derive(Debug)]
pub struct BlockEditorModel<Editor> {
    page_editor: Editor,
    rows: BlockRows,
    selection: Option<TextSelection>,
    /// The text that an input method composes now, for example the letters of a Japanese word
    /// before the user selects the kanji.
    marked_byte_range: Option<Range<usize>>,
    /// The kind of the last change of text, or `None` after a movement of the caret.
    last_text_edit: Option<TextEditKind>,
}

impl<Editor: OpenPageEditor> BlockEditorModel<Editor> {
    /// Makes the model of an open page, with the caret at the start of the first block that has
    /// text.
    pub fn new(page_editor: Editor) -> Self {
        let rows = BlockRows::from_page(page_editor.page());
        let mut model = Self {
            page_editor,
            rows,
            selection: None,
            marked_byte_range: None,
            last_text_edit: None,
        };
        model.selection = model
            .find_text_row(0, RowDirection::Down)
            .and_then(|row| model.rows.key_of_row(row))
            .map(|block| TextSelection::from_caret(block, 0));
        model
    }

    /// Returns the page as it is now.
    pub fn page(&self) -> &Page {
        self.page_editor.page()
    }

    /// Returns the rows of the virtual list.
    pub fn rows(&self) -> &BlockRows {
        &self.rows
    }

    /// Returns the selection, or `None` when the page has no block with text.
    pub fn selection(&self) -> Option<TextSelection> {
        self.selection
    }

    /// Returns the marked text of an input method in the block of the selection, if any.
    pub fn marked_byte_range(&self) -> Option<Range<usize>> {
        self.marked_byte_range.clone()
    }

    /// Returns the text of the block of a row, or `None` for a divider, a table, or no row.
    pub fn text_of_row(&self, row: usize) -> Option<&str> {
        let block = self.rows.block_of_row(self.page(), row)?;
        block_text::read_block_text(block.content())
    }

    /// Returns the text of a block, or `None` for a divider, a table, or a key that is not in
    /// the page.
    pub fn text_of_block(&self, block: BlockKey) -> Option<&str> {
        let block = self.rows.block_of_key(self.page(), block)?;
        block_text::read_block_text(block.content())
    }

    /// Returns the text of the block of the selection.
    pub fn selected_block_text(&self) -> Option<&str> {
        self.text_of_block(self.selection?.block())
    }

    /// Returns the selected text, or `None` when the selection is a caret.
    pub fn selected_text(&self) -> Option<&str> {
        let selection = self.selection.filter(|selection| !selection.is_caret())?;
        self.selected_block_text()?.get(selection.byte_range())
    }

    /// Returns the row before or after `row` that has text, or `None` at the end of the page.
    ///
    /// The view uses it to move the caret up or down from the first or the last line of a block.
    pub fn find_adjacent_text_row(&self, row: usize, direction: RowDirection) -> Option<usize> {
        let start = match direction {
            RowDirection::Up => row.checked_sub(1)?,
            RowDirection::Down => row + 1,
        };
        self.find_text_row(start, direction)
    }

    /// Returns `start` or the first row after or before it that has text.
    fn find_text_row(&self, start: usize, direction: RowDirection) -> Option<usize> {
        let mut row = start;
        loop {
            if row >= self.rows.row_count() {
                return None;
            }
            if self.text_of_row(row).is_some() {
                return Some(row);
            }
            row = match direction {
                RowDirection::Up => row.checked_sub(1)?,
                RowDirection::Down => row + 1,
            };
        }
    }

    /// Puts the selection in the text of a block. The offsets move to character boundaries.
    ///
    /// The marked text of an input method ends. Nothing changes for a block with no text.
    pub fn select_text(
        &mut self,
        block: BlockKey,
        anchor_byte_offset: usize,
        head_byte_offset: usize,
    ) {
        let Some(text) = self.text_of_block(block) else {
            return;
        };
        let anchor = move_to_character_boundary(text, anchor_byte_offset);
        let head = move_to_character_boundary(text, head_byte_offset);
        self.set_selection(TextSelection::new(block, anchor, head));
    }

    /// Moves the head of the selection to an offset in its block, for a drag or a Shift-click.
    pub fn extend_selection_to(&mut self, head_byte_offset: usize) {
        let Some(selection) = self.selection else {
            return;
        };
        self.select_text(
            selection.block(),
            selection.anchor_byte_offset(),
            head_byte_offset,
        );
    }

    /// Selects the word at an offset, for a double-click.
    pub fn select_word_at(&mut self, block: BlockKey, byte_offset: usize) {
        let Some(text) = self.text_of_block(block) else {
            return;
        };
        let word = caret_movement::find_word_range_at(text, byte_offset);
        self.set_selection(TextSelection::new(block, word.start, word.end));
    }

    /// Selects all the text of the block of the selection (Command+A, or a triple-click).
    pub fn select_block_text(&mut self, block: BlockKey) {
        let Some(text) = self.text_of_block(block) else {
            return;
        };
        let text_length = text.len();
        self.set_selection(TextSelection::new(block, 0, text_length));
    }

    /// Moves the caret one step, or extends the selection one step.
    ///
    /// A move of a selection to the previous or the next character makes a caret at the start
    /// or the end of the selection, as macOS does. An extension does not go out of the block.
    pub fn move_caret(&mut self, step: CaretStep, selection_change: SelectionChange) {
        let Some(selection) = self.selection else {
            return;
        };
        let Some(text) = self.text_of_block(selection.block()) else {
            return;
        };
        let head = selection.head_byte_offset();
        let range = selection.byte_range();
        let collapses = selection_change == SelectionChange::MoveCaret && !selection.is_caret();
        let new_head = match step {
            CaretStep::PreviousCharacter if collapses => range.start,
            CaretStep::NextCharacter if collapses => range.end,
            CaretStep::PreviousCharacter if head == 0 => {
                return self.move_caret_to_adjacent_block(selection_change, RowDirection::Up);
            }
            CaretStep::NextCharacter if head == text.len() => {
                return self.move_caret_to_adjacent_block(selection_change, RowDirection::Down);
            }
            CaretStep::PreviousCharacter => {
                caret_movement::find_previous_character_boundary(text, head)
            }
            CaretStep::NextCharacter => caret_movement::find_next_character_boundary(text, head),
            CaretStep::PreviousWord => caret_movement::find_previous_word_boundary(text, head),
            CaretStep::NextWord => caret_movement::find_next_word_boundary(text, head),
            CaretStep::BlockStart => 0,
            CaretStep::BlockEnd => text.len(),
        };
        self.put_head(new_head, selection_change);
    }

    /// Moves the head to an offset in the block of the selection.
    pub fn put_head(&mut self, head_byte_offset: usize, selection_change: SelectionChange) {
        let Some(selection) = self.selection else {
            return;
        };
        let anchor = match selection_change {
            SelectionChange::MoveCaret => head_byte_offset,
            SelectionChange::ExtendSelection => selection.anchor_byte_offset(),
        };
        self.select_text(selection.block(), anchor, head_byte_offset);
    }

    /// Moves the caret to the end of the previous block or to the start of the next block.
    ///
    /// An extension stays in its block: it goes to the start or the end of the block.
    fn move_caret_to_adjacent_block(
        &mut self,
        selection_change: SelectionChange,
        direction: RowDirection,
    ) {
        let Some(selection) = self.selection else {
            return;
        };
        if selection_change == SelectionChange::ExtendSelection {
            return;
        }
        let Some(row) = self.rows.row_of_key(selection.block()) else {
            return;
        };
        let Some(adjacent_row) = self.find_adjacent_text_row(row, direction) else {
            return;
        };
        let Some(adjacent_block) = self.rows.key_of_row(adjacent_row) else {
            return;
        };
        let byte_offset = match direction {
            RowDirection::Up => self.text_of_row(adjacent_row).map_or(0, str::len),
            RowDirection::Down => 0,
        };
        self.set_selection(TextSelection::from_caret(adjacent_block, byte_offset));
    }

    /// Puts the text in the place of the selection, for a typed key or a paste.
    ///
    /// The caret goes to the end of the new text. When an input method has marked text, the
    /// new text goes in the place of the marked text, and the composition ends.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn replace_selected_text(&mut self, text: &str) -> Result<ChangedRows, OperationError> {
        self.replace_text_in_range(None, text)
    }

    /// Puts the text in the place of a range of the block of the selection, and ends the
    /// composition of an input method.
    ///
    /// With no range, the model uses the marked text, or else the selection. A range outside
    /// the text gets smaller until it fits.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn replace_text_in_range(
        &mut self,
        byte_range: Option<Range<usize>>,
        text: &str,
    ) -> Result<ChangedRows, OperationError> {
        let edit_kind = if self.marked_byte_range.is_some() {
            TextEditKind::Composition
        } else {
            TextEditKind::Typing
        };
        let Some(inserted) = self.replace_range(byte_range, text, edit_kind)? else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        self.marked_byte_range = None;
        self.put_caret_after_edit(inserted.block, inserted.byte_range.end, edit_kind);
        Ok(inserted.changed_rows)
    }

    /// Puts the text of an input method in the place of a range, and marks the new text.
    ///
    /// With no range, the model uses the marked text, or else the selection. The selection
    /// becomes `selected_range_in_text`, a range in the new text. With no such range, the caret
    /// goes to the end of the new text. An empty text ends the composition.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn replace_and_mark_text(
        &mut self,
        byte_range: Option<Range<usize>>,
        text: &str,
        selected_range_in_text: Option<Range<usize>>,
    ) -> Result<ChangedRows, OperationError> {
        let Some(inserted) = self.replace_range(byte_range, text, TextEditKind::Composition)?
        else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        let start = inserted.byte_range.start;
        let selected = selected_range_in_text.map_or(text.len()..text.len(), |range| {
            move_to_character_boundary(text, range.start)
                ..move_to_character_boundary(text, range.end)
        });
        self.selection = Some(TextSelection::new(
            inserted.block,
            start + selected.start,
            start + selected.end,
        ));
        self.marked_byte_range = (!text.is_empty()).then_some(inserted.byte_range);
        self.last_text_edit = Some(TextEditKind::Composition);
        Ok(inserted.changed_rows)
    }

    /// Ends the composition of an input method. The marked text stays as plain text.
    pub fn unmark_text(&mut self) {
        self.marked_byte_range = None;
    }

    /// Deletes the selection. When the selection is a caret, deletes one unit before the caret.
    ///
    /// At the start of a block, nothing changes. Task 2.1 joins the block to the previous block.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn delete_backward(&mut self, unit: DeletionUnit) -> Result<ChangedRows, OperationError> {
        let Some((selection, text)) = self.selection_and_text() else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        let head = selection.head_byte_offset();
        let start = match unit {
            DeletionUnit::Character => caret_movement::find_previous_character_boundary(text, head),
            DeletionUnit::Word => caret_movement::find_previous_word_boundary(text, head),
        };
        let range = if selection.is_caret() {
            start..head
        } else {
            selection.byte_range()
        };
        self.delete_range(range, TextEditKind::BackwardDeletion)
    }

    /// Deletes the selection. When the selection is a caret, deletes one unit after the caret.
    ///
    /// At the end of a block, nothing changes. Task 2.1 joins the next block to the block.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn delete_forward(&mut self, unit: DeletionUnit) -> Result<ChangedRows, OperationError> {
        let Some((selection, text)) = self.selection_and_text() else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        let head = selection.head_byte_offset();
        let end = match unit {
            DeletionUnit::Character => caret_movement::find_next_character_boundary(text, head),
            DeletionUnit::Word => caret_movement::find_next_word_boundary(text, head),
        };
        let range = if selection.is_caret() {
            head..end
        } else {
            selection.byte_range()
        };
        self.delete_range(range, TextEditKind::ForwardDeletion)
    }

    /// Deletes from the start of a range to the caret, for Command+Backspace.
    ///
    /// The view gives the start of the visual line. A selection that is not a caret is deleted
    /// in place of the range.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn delete_to_offset(&mut self, byte_offset: usize) -> Result<ChangedRows, OperationError> {
        let Some((selection, text)) = self.selection_and_text() else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        let byte_offset = move_to_character_boundary(text, byte_offset);
        let head = selection.head_byte_offset();
        let range = if selection.is_caret() {
            byte_offset.min(head)..byte_offset.max(head)
        } else {
            selection.byte_range()
        };
        self.delete_range(range, TextEditKind::BackwardDeletion)
    }

    /// Deletes the selected text and returns it, for Command+X.
    ///
    /// Returns `None` when the selection is a caret. Then nothing changes.
    ///
    /// # Errors
    ///
    /// Returns the error of the page editor. Then the page and the selection do not change.
    pub fn cut_selected_text(&mut self) -> Result<Option<(String, ChangedRows)>, OperationError> {
        let Some(selected_text) = self.selected_text().map(str::to_owned) else {
            return Ok(None);
        };
        let Some(selection) = self.selection else {
            return Ok(None);
        };
        self.last_text_edit = None;
        let changed_rows =
            self.delete_range(selection.byte_range(), TextEditKind::BackwardDeletion)?;
        self.last_text_edit = None;
        Ok(Some((selected_text, changed_rows)))
    }

    /// Returns the selection and the text of its block.
    fn selection_and_text(&self) -> Option<(TextSelection, &str)> {
        let selection = self.selection?;
        Some((selection, self.text_of_block(selection.block())?))
    }

    /// Deletes a range of the block of the selection and puts the caret at its start.
    fn delete_range(
        &mut self,
        byte_range: Range<usize>,
        edit_kind: TextEditKind,
    ) -> Result<ChangedRows, OperationError> {
        if byte_range.is_empty() {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        }
        let Some(inserted) = self.replace_range(Some(byte_range), "", edit_kind)? else {
            return Ok(ChangedRows::ContentOfRows(Vec::new()));
        };
        self.marked_byte_range = None;
        self.put_caret_after_edit(inserted.block, inserted.byte_range.start, edit_kind);
        Ok(inserted.changed_rows)
    }

    /// Puts a text in the place of a range of the block of the selection.
    ///
    /// Returns `None` when there is no selection or when nothing changes.
    fn replace_range(
        &mut self,
        byte_range: Option<Range<usize>>,
        text: &str,
        edit_kind: TextEditKind,
    ) -> Result<Option<InsertedText>, OperationError> {
        let Some((selection, block_text)) = self.selection_and_text() else {
            return Ok(None);
        };
        let block = selection.block();
        let range = byte_range
            .or_else(|| self.marked_byte_range.clone())
            .unwrap_or_else(|| selection.byte_range());
        let range = move_to_character_boundary(block_text, range.start)
            ..move_to_character_boundary(block_text, range.end);
        if range.is_empty() && text.is_empty() {
            return Ok(None);
        }
        let mut operations = Vec::with_capacity(2);
        if !range.is_empty() {
            operations.push(Operation::DeleteText {
                block,
                byte_range: range.clone(),
            });
        }
        if !text.is_empty() {
            operations.push(Operation::InsertText {
                block,
                byte_offset: range.start,
                text: text.to_owned(),
            });
        }
        let undo_grouping = self.select_undo_grouping(edit_kind, selection);
        let changes = self
            .page_editor
            .apply_operations(operations, undo_grouping)?;
        let changed_rows = self
            .rows
            .apply_page_changes(self.page_editor.page(), &changes);
        Ok(Some(InsertedText {
            block,
            byte_range: range.start..range.start + text.len(),
            changed_rows,
        }))
    }

    /// Returns how the next change of text joins the undo history.
    ///
    /// A change joins the last undo step when it continues the last change: the same kind, at
    /// a caret, with no movement between them. Thus one undo removes a typed word or a
    /// composition.
    fn select_undo_grouping(
        &self,
        edit_kind: TextEditKind,
        selection: TextSelection,
    ) -> UndoGrouping {
        let continues = self.last_text_edit == Some(edit_kind)
            && (selection.is_caret() || edit_kind == TextEditKind::Composition);
        if continues {
            UndoGrouping::JoinLastStep
        } else {
            UndoGrouping::StartNewStep
        }
    }

    /// Puts a caret after a change of text and keeps the kind of the change for the undo grouping.
    fn put_caret_after_edit(
        &mut self,
        block: BlockKey,
        byte_offset: usize,
        edit_kind: TextEditKind,
    ) {
        self.selection = Some(TextSelection::from_caret(block, byte_offset));
        self.last_text_edit = Some(edit_kind);
    }

    /// Sets the selection after a movement or a click. The composition and the undo group end.
    fn set_selection(&mut self, selection: TextSelection) {
        self.selection = Some(selection);
        self.marked_byte_range = None;
        self.last_text_edit = None;
    }
}

/// The direction to look for a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowDirection {
    /// To the rows before the row.
    Up,
    /// To the rows after the row.
    Down,
}

/// The result of one change of text in a block.
#[derive(Debug)]
struct InsertedText {
    block: BlockKey,
    /// The range of the new text in the block after the change.
    byte_range: Range<usize>,
    changed_rows: ChangedRows,
}

/// Returns the offset, moved back to the start of its character and to the end of the text.
fn move_to_character_boundary(text: &str, byte_offset: usize) -> usize {
    text.floor_char_boundary(byte_offset)
}

#[cfg(test)]
mod tests {
    use mind_core::contract::blocks::{Block, BlockContent};
    use mind_core::contract::inlines::InlineText;

    use super::*;
    use crate::editor::in_memory_page_editor::InMemoryPageEditor;

    fn key(number: u64) -> BlockKey {
        BlockKey::from_number(number)
    }

    fn text_block(number: u64, text: &str) -> Block {
        Block::new(
            key(number),
            BlockContent::Text(InlineText::from_plain_text(text)),
        )
    }

    /// A page with a text block, a divider, and a second text block.
    fn model_of_page() -> BlockEditorModel<InMemoryPageEditor> {
        let page = Page::new(
            None,
            vec![
                text_block(1, "héllo world"),
                Block::new(key(2), BlockContent::Divider),
                text_block(3, "next"),
            ],
        );
        BlockEditorModel::new(InMemoryPageEditor::new(page))
    }

    fn caret(model: &BlockEditorModel<InMemoryPageEditor>) -> (BlockKey, usize) {
        let selection = model.selection().unwrap();
        assert!(selection.is_caret());
        (selection.block(), selection.head_byte_offset())
    }

    #[test]
    fn caret_starts_in_first_block_with_text() {
        let page = Page::new(
            None,
            vec![
                Block::new(key(9), BlockContent::Divider),
                text_block(4, "a"),
            ],
        );
        let model = BlockEditorModel::new(InMemoryPageEditor::new(page));
        assert_eq!(caret(&model), (key(4), 0));
    }

    #[test]
    fn typing_inserts_at_caret_and_changes_only_that_row() {
        let mut model = model_of_page();
        model.select_text(key(1), 1, 1);
        let changed_rows = model.replace_selected_text("ab").unwrap();
        assert_eq!(changed_rows, ChangedRows::ContentOfRows(vec![0]));
        assert_eq!(model.text_of_block(key(1)), Some("habéllo world"));
        assert_eq!(caret(&model), (key(1), 3));
    }

    #[test]
    fn typing_replaces_selection() {
        let mut model = model_of_page();
        model.select_text(key(1), 13, 7);
        assert_eq!(model.selected_text(), Some("world"));
        model.replace_selected_text("you").unwrap();
        assert_eq!(model.text_of_block(key(1)), Some("héllo you"));
        assert_eq!(caret(&model), (key(1), 10));
    }

    #[test]
    fn offsets_in_a_character_move_to_its_start() {
        let mut model = model_of_page();
        // Byte 2 is in the two bytes of "é".
        model.select_text(key(1), 2, 2);
        assert_eq!(caret(&model), (key(1), 1));
    }

    #[test]
    fn caret_skips_a_divider_between_blocks() {
        let mut model = model_of_page();
        model.select_text(key(1), 12, 12);
        model.move_caret(CaretStep::NextCharacter, SelectionChange::MoveCaret);
        assert_eq!(caret(&model), (key(3), 0));
        model.move_caret(CaretStep::PreviousCharacter, SelectionChange::MoveCaret);
        assert_eq!(caret(&model), (key(1), 12));
    }

    #[test]
    fn extension_stays_in_its_block() {
        let mut model = model_of_page();
        model.select_text(key(3), 0, 0);
        model.move_caret(
            CaretStep::PreviousCharacter,
            SelectionChange::ExtendSelection,
        );
        assert_eq!(caret(&model), (key(3), 0));
        model.move_caret(CaretStep::NextWord, SelectionChange::ExtendSelection);
        assert_eq!(model.selected_text(), Some("next"));
    }

    #[test]
    fn move_of_a_selection_collapses_to_its_edge() {
        let mut model = model_of_page();
        model.select_text(key(1), 3, 7);
        model.move_caret(CaretStep::PreviousCharacter, SelectionChange::MoveCaret);
        assert_eq!(caret(&model), (key(1), 3));
        model.select_text(key(1), 7, 3);
        model.move_caret(CaretStep::NextCharacter, SelectionChange::MoveCaret);
        assert_eq!(caret(&model), (key(1), 7));
    }

    #[test]
    fn backspace_deletes_a_full_character_and_a_word() {
        let mut model = model_of_page();
        model.select_text(key(1), 3, 3);
        model.delete_backward(DeletionUnit::Character).unwrap();
        assert_eq!(model.text_of_block(key(1)), Some("hllo world"));
        model.select_text(key(1), 10, 10);
        model.delete_backward(DeletionUnit::Word).unwrap();
        assert_eq!(model.text_of_block(key(1)), Some("hllo "));
    }

    #[test]
    fn backspace_at_block_start_changes_nothing() {
        let mut model = model_of_page();
        model.select_text(key(3), 0, 0);
        let changed_rows = model.delete_backward(DeletionUnit::Character).unwrap();
        assert_eq!(changed_rows, ChangedRows::ContentOfRows(Vec::new()));
        assert_eq!(model.text_of_block(key(1)), Some("héllo world"));
        assert_eq!(model.text_of_block(key(3)), Some("next"));
    }

    #[test]
    fn cut_returns_and_removes_the_selected_text() {
        let mut model = model_of_page();
        model.select_text(key(1), 0, 7);
        let (cut_text, _) = model.cut_selected_text().unwrap().unwrap();
        assert_eq!(cut_text, "héllo ");
        assert_eq!(model.text_of_block(key(1)), Some("world"));
        model.select_text(key(1), 2, 2);
        assert_eq!(model.cut_selected_text().unwrap(), None);
    }

    #[test]
    fn composition_marks_text_and_commit_replaces_it() {
        let mut model = model_of_page();
        model.select_text(key(3), 4, 4);
        model.replace_and_mark_text(None, "k", None).unwrap();
        model
            .replace_and_mark_text(None, "かn", Some(1..1))
            .unwrap();
        assert_eq!(model.text_of_block(key(3)), Some("nextかn"));
        assert_eq!(model.marked_byte_range(), Some(4..8));
        // The range in the new text is in bytes: byte 1 is in "か", thus it moves to 0.
        assert_eq!(caret(&model), (key(3), 4));
        model.replace_text_in_range(None, "漢").unwrap();
        assert_eq!(model.text_of_block(key(3)), Some("next漢"));
        assert_eq!(model.marked_byte_range(), None);
        assert_eq!(caret(&model), (key(3), 7));
    }

    #[test]
    fn typed_letters_join_one_undo_step_until_the_caret_moves() {
        let mut model = model_of_page();
        model.select_text(key(3), 4, 4);
        model.replace_selected_text("a").unwrap();
        model.replace_selected_text("b").unwrap();
        model.move_caret(CaretStep::BlockStart, SelectionChange::MoveCaret);
        model.replace_selected_text("c").unwrap();
        model.page_editor.undo_last_step();
        assert_eq!(
            model.page().find_block(key(3)).map(Block::content),
            Some(&BlockContent::Text(InlineText::from_plain_text("nextab")))
        );
        model.page_editor.undo_last_step();
        assert_eq!(
            model.page().find_block(key(3)).map(Block::content),
            Some(&BlockContent::Text(InlineText::from_plain_text("next")))
        );
    }
}
