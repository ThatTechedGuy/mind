//! The signatures of the operations module: apply operations to an open page, undo, and redo
//! (PRD E6).

use crate::contract::operations::{Operation, OperationError, PageChange, UndoGrouping};
use crate::contract::pages::Page;

/// One open page with its undo history.
///
/// The undo history is in memory. It ends when the page closes.
///
/// Each implementation must keep this behaviour:
/// - The model work for one key takes less than 0.1 ms on a page of 10,000 blocks.
/// - Undo of an undo step gives the page before that step, with the same block keys.
/// - A new undo step removes each step that redo can do.
pub trait OpenPageEditor {
    /// Returns the page as it is now.
    fn page(&self) -> &Page;

    /// Applies the operations in their order and adds them to the undo history.
    ///
    /// Returns each change, for the views and for [`PageTextWriter::write_page_changes`].
    ///
    /// # Errors
    ///
    /// Returns the error of the first operation that does not apply. Then the page and the
    /// undo history do not change.
    ///
    /// [`PageTextWriter::write_page_changes`]: crate::contract::page_markdown::PageTextWriter::write_page_changes
    fn apply_operations(
        &mut self,
        operations: Vec<Operation>,
        undo_grouping: UndoGrouping,
    ) -> Result<Vec<PageChange>, OperationError>;

    /// Removes the changes of the last undo step from the page.
    ///
    /// Returns each change. The list is empty when the history has no undo step.
    fn undo_last_step(&mut self) -> Vec<PageChange>;

    /// Applies again the step that the last undo removed.
    ///
    /// Returns each change. The list is empty when the history has no such step.
    fn redo_last_undone_step(&mut self) -> Vec<PageChange>;
}
