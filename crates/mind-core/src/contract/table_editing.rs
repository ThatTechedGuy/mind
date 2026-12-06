//! The signatures of the table module: the changes to a table block (PRD E9, E19).

use std::error::Error;
use std::fmt;

use crate::contract::inlines::InlineText;
use crate::contract::sort_direction::SortDirection;
use crate::contract::tables::{Table, TableColumnAlignment};

/// One row of a table: the header row, or a row below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TableRowPosition {
    /// The header row.
    Header,
    /// A row below the header row. The first row is 0.
    Row(usize),
}

/// One change to a table. The first row and the first column are 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TableEdit {
    /// Puts a new text in one cell.
    ReplaceCell {
        /// The row of the cell.
        row: TableRowPosition,
        /// The column of the cell.
        column_index: usize,
        /// The new text of the cell.
        text: InlineText,
    },
    /// Inserts a row of empty cells before the row `row_index`.
    InsertRow {
        /// The position of the new row. The number of rows puts the row at the end.
        row_index: usize,
    },
    /// Removes one row below the header row.
    RemoveRow {
        /// The row to remove.
        row_index: usize,
    },
    /// Moves one row below the header row.
    MoveRow {
        /// The row to move.
        row_index: usize,
        /// The position of the row after the move.
        new_row_index: usize,
    },
    /// Inserts a column of empty cells before the column `column_index`.
    InsertColumn {
        /// The position of the new column. The number of columns puts the column at the end.
        column_index: usize,
    },
    /// Removes one column. A table keeps its last column.
    RemoveColumn {
        /// The column to remove.
        column_index: usize,
    },
    /// Moves one column.
    MoveColumn {
        /// The column to move.
        column_index: usize,
        /// The position of the column after the move.
        new_column_index: usize,
    },
    /// Gives a new alignment to one column.
    AlignColumn {
        /// The column to align.
        column_index: usize,
        /// The new alignment.
        alignment: TableColumnAlignment,
    },
    /// Sorts the rows below the header row by the text of one column.
    SortRows {
        /// The column that gives the order.
        column_index: usize,
        /// The direction of the sort operation.
        direction: SortDirection,
    },
}

/// The error for a table edit that does not apply to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TableEditError {
    /// The table has no row at this position.
    RowNotInTable(usize),
    /// The table has no column at this position.
    ColumnNotInTable(usize),
    /// The edit removes the last column of the table.
    LastColumnRemoved,
}

impl fmt::Display for TableEditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RowNotInTable(row_index) => write!(formatter, "the table has no row {row_index}"),
            Self::ColumnNotInTable(column_index) => {
                write!(formatter, "the table has no column {column_index}")
            }
            Self::LastColumnRemoved => formatter.write_str("a table must keep its last column"),
        }
    }
}

impl Error for TableEditError {}

/// Changes a table. The editor puts the result in the block with
/// [`Operation::ReplaceBlockContent`].
///
/// Each implementation must keep this behaviour: a sort operation with equal texts keeps the
/// order that the rows had. It sorts numbers by their value.
///
/// [`Operation::ReplaceBlockContent`]: crate::contract::operations::Operation::ReplaceBlockContent
pub trait TableEditor {
    /// Returns the table after one edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the table has no such row or column, or if the edit removes the
    /// last column.
    fn apply_table_edit(&self, table: &Table, edit: TableEdit) -> Result<Table, TableEditError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_message_names_the_row_or_the_column() {
        assert_eq!(
            TableEditError::RowNotInTable(4).to_string(),
            "the table has no row 4"
        );
        assert_eq!(
            TableEditError::ColumnNotInTable(2).to_string(),
            "the table has no column 2"
        );
    }
}
