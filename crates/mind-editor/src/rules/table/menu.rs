//! What: This file is responsible for the table menu. It tells which actions the menu shows for a
//! row, a column, or a cell, gives the name of each action, and makes the ops of an action.
//! Why: the row and column handles, a right-click, and "/" in a cell open one menu (step 5.3 of
//! Slice 5). The Mac app and the iPhone app must show the same actions and make the same ops.
//! How: `TablePart` is what the menu opened on, and `TableAction` is one entry. `edit` gives
//! the ops of an action and the caret after them. To add an entry, add a variant to
//! `TableAction`, put it in the lists of `TableAction::of`, and give it a name and an arm in
//! `edit`: each `match` has no `_` arm, thus the compiler finds each place. Rows and columns
//! are in `rows` and `columns`, a sort is in `sort`, a clear is in `cells`, the widths are in
//! `widths`, and the menu itself sets the headers.

use crate::{BlockKind, Caret, Document, Op, Selection, outline};

use super::{
    cells::clear,
    columns::{delete_columns, duplicate_columns, insert_column},
    grid::{column_cells, columns_of, row_of, rows_of},
    range::{CellRange, cells_of},
    rows::{delete_rows, duplicate_rows, insert_row},
    sort::sort_column,
    table_of,
};

/// The part of a table that the menu opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePart {
    /// A row, by the index of its row block, as its handle gives it.
    Row(usize),
    /// A column, by the index of one of its cells, as its handle gives it.
    Column(usize),
    /// A cell, by its index, as a right-click or "/" in the cell gives it.
    Cell(usize),
}

impl TablePart {
    /// The index of the block of the part.
    pub fn block(self) -> usize {
        match self {
            Self::Row(block) | Self::Column(block) | Self::Cell(block) => block,
        }
    }

    /// The same part, with the block at `index`, such as after an edit moved it.
    pub fn at(self, index: usize) -> Self {
        match self {
            Self::Row(_) => Self::Row(index),
            Self::Column(_) => Self::Column(index),
            Self::Cell(_) => Self::Cell(index),
        }
    }

    /// The cell of the part. A row gives its first cell.
    pub(super) fn cell(self) -> usize {
        match self {
            Self::Row(row) => row + 1,
            Self::Column(cell) | Self::Cell(cell) => cell,
        }
    }

    /// The cells of the part, in the order of the page: the cells of a row, the cells of a
    /// column, or one cell. Empty when the block of the part is not in a table.
    pub fn cells(self, document: &Document) -> Vec<usize> {
        match self {
            Self::Row(row) => (row + 1..document.children_end(row)).collect(),
            Self::Column(cell) => match table_of(document, cell) {
                Some(table) => column_cells(document, table, cell - row_of(document, cell) - 1),
                None => Vec::new(),
            },
            Self::Cell(cell) => vec![cell],
        }
    }
}

/// One entry of the table menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAction {
    /// Add an empty row above.
    InsertAbove,
    /// Add an empty row below.
    InsertBelow,
    /// Add an empty column at the left.
    InsertLeft,
    /// Add an empty column at the right.
    InsertRight,
    /// Put a copy of the row, or of the rows of the selected range of cells, below them.
    DuplicateRow,
    /// Put a copy of the column, or of the columns of the selected range of cells, at their
    /// right.
    DuplicateColumn,
    /// Remove the text of the cells of the part, or of the selected range of cells.
    ClearContents,
    /// Remove the row, or the rows of the selected range of cells. All the rows remove the
    /// table.
    DeleteRow,
    /// Remove the column, or the columns of the selected range of cells. All the columns
    /// remove the table.
    DeleteColumn,
    /// Make the first row a header, or a normal row again.
    HeaderRow,
    /// Make the first column a header, or a normal column again.
    HeaderColumn,
    /// Put the rows in the order of the text of the column, from A to Z.
    SortAscending,
    /// Put the rows in the order of the text of the column, from Z to A.
    SortDescending,
    /// Give the cells a fill. The view first asks the colour, and `cells::fill` makes the op.
    Fill,
    /// Make the table as wide as the page. The view gives the width of the page, and
    /// `widths::fit` makes the op.
    FitToPageWidth,
    /// Put a copy of the table with its text below it.
    DuplicateTable,
    /// Remove the table with all its rows.
    DeleteTable,
}

impl TableAction {
    /// The entries of the menu of `part`, in their order.
    pub fn of(part: TablePart) -> &'static [Self] {
        use TableAction::*;
        match part {
            TablePart::Row(_) => &[
                InsertAbove,
                InsertBelow,
                DuplicateRow,
                ClearContents,
                DeleteRow,
                HeaderRow,
                HeaderColumn,
                Fill,
                FitToPageWidth,
                DuplicateTable,
                DeleteTable,
            ],
            TablePart::Column(_) => &[
                InsertLeft,
                InsertRight,
                DuplicateColumn,
                ClearContents,
                DeleteColumn,
                HeaderRow,
                HeaderColumn,
                SortAscending,
                SortDescending,
                Fill,
                FitToPageWidth,
                DuplicateTable,
                DeleteTable,
            ],
            TablePart::Cell(_) => &[
                InsertAbove,
                InsertBelow,
                InsertLeft,
                InsertRight,
                DuplicateRow,
                DuplicateColumn,
                ClearContents,
                DeleteRow,
                DeleteColumn,
                HeaderRow,
                HeaderColumn,
                SortAscending,
                SortDescending,
                Fill,
                FitToPageWidth,
                DuplicateTable,
                DeleteTable,
            ],
        }
    }

    /// The name of the entry in the menu.
    pub fn name(self) -> &'static str {
        match self {
            Self::InsertAbove => "Insert above",
            Self::InsertBelow => "Insert below",
            Self::InsertLeft => "Insert left",
            Self::InsertRight => "Insert right",
            Self::DuplicateRow => "Duplicate row",
            Self::DuplicateColumn => "Duplicate column",
            Self::ClearContents => "Clear contents",
            Self::DeleteRow => "Delete row",
            Self::DeleteColumn => "Delete column",
            Self::HeaderRow => "Header row",
            Self::HeaderColumn => "Header column",
            Self::SortAscending => "Sort A → Z",
            Self::SortDescending => "Sort Z → A",
            Self::Fill => "Fill colour",
            Self::FitToPageWidth => "Fit to page width",
            Self::DuplicateTable => "Duplicate table",
            Self::DeleteTable => "Delete table",
        }
    }

    /// The name of the entry in the menu of `part`. It tells the number of the rows or the
    /// columns that the entry changes when `selection` holds more than one of them.
    pub fn label(
        self,
        document: &Document,
        part: TablePart,
        selection: Option<Selection>,
    ) -> String {
        let Some(range) = CellRange::holding(document, selection, part.cell()) else {
            return self.name().to_owned();
        };
        let columns = range.columns.1 - range.columns.0 + 1;
        let (verb, count, noun) = match self {
            Self::DuplicateRow => ("Duplicate", range.rows(document).count(), "rows"),
            Self::DeleteRow => ("Delete", range.rows(document).count(), "rows"),
            Self::DuplicateColumn => ("Duplicate", columns, "columns"),
            Self::DeleteColumn => ("Delete", columns, "columns"),
            Self::InsertAbove
            | Self::InsertBelow
            | Self::InsertLeft
            | Self::InsertRight
            | Self::ClearContents
            | Self::HeaderRow
            | Self::HeaderColumn
            | Self::SortAscending
            | Self::SortDescending
            | Self::Fill
            | Self::FitToPageWidth
            | Self::DuplicateTable
            | Self::DeleteTable => return self.name().to_owned(),
        };
        match count {
            1 => self.name().to_owned(),
            _ => format!("{verb} {count} {noun}"),
        }
    }

    /// True when the name has `query` in it, with no regard to capitals. The menu of "/" in a
    /// cell shows only these entries while the user types after "/".
    pub fn matches(self, query: &str) -> bool {
        self.name().to_lowercase().contains(&query.to_lowercase())
    }

    /// True when the entry is on in the table of block `block`: a header row or a header
    /// column. The menu shows a check on it.
    pub fn is_on(self, document: &Document, block: usize) -> bool {
        let values = table_of(document, block).and_then(|t| document.blocks()[t].kind().table());
        let Some(values) = values else {
            return false;
        };
        match self {
            Self::HeaderRow => values.header_row,
            Self::HeaderColumn => values.header_column,
            Self::InsertAbove
            | Self::InsertBelow
            | Self::InsertLeft
            | Self::InsertRight
            | Self::DuplicateRow
            | Self::DuplicateColumn
            | Self::ClearContents
            | Self::DeleteRow
            | Self::DeleteColumn
            | Self::SortAscending
            | Self::SortDescending
            | Self::Fill
            | Self::FitToPageWidth
            | Self::DuplicateTable
            | Self::DeleteTable => false,
        }
    }
}

/// The ops of `action` on `part`, and the caret after them, or `None` when the caret stays
/// where it is. `None` in all when the block of the part is not in a table. When `selection`
/// is a range of cells that holds the cell of the part, Clear contents, and the copy and the
/// removal of rows and columns change all of the range, as a fill does. A clear of a range keeps the range. `Fill`
/// gives no op, because it needs a colour: the view asks it, and `cells::fill` makes the op.
/// Also `FitToPageWidth` gives no op, because it needs the width of the page: the view gives
/// it to `widths::fit`.
pub fn edit(
    document: &Document,
    part: TablePart,
    action: TableAction,
    selection: Option<Selection>,
) -> Option<(Vec<Op>, Option<Caret>)> {
    let cell = part.cell();
    let table = table_of(document, cell)?;
    let row = row_of(document, cell);
    let column = cell - row - 1;
    let range = CellRange::holding(document, selection, cell);
    let rows = range.map_or((row, row), |range| range.rows);
    let columns = range.map_or((column, column), |range| range.columns);
    let (ops, caret) = match action {
        TableAction::InsertAbove => insert_row(document, row, false, column),
        TableAction::InsertBelow => insert_row(document, row, true, column),
        TableAction::InsertLeft => insert_column(document, (table, row), column),
        TableAction::InsertRight => insert_column(document, (table, row), column + 1),
        TableAction::DuplicateRow => duplicate_rows(document, rows, column),
        TableAction::DuplicateColumn => duplicate_columns(document, (table, row), columns),
        TableAction::DeleteRow => delete_rows(document, (table, rows), column),
        TableAction::DeleteColumn => delete_columns(document, (table, row), columns),
        TableAction::SortAscending => sort_column(document, (table, row), column, true),
        TableAction::SortDescending => sort_column(document, (table, row), column, false),
        TableAction::ClearContents => {
            let cells = cells_of(document, part, selection);
            // A range of more cells than the part stays, thus the caret does not move.
            let caret = (cells == part.cells(document)).then_some(Caret::new(cell, 0));
            return Some((clear(document, cells), caret));
        }
        TableAction::DuplicateTable => {
            // The caret goes into the same cell of the copy, which starts after the table.
            let copy = document.children_end(table) - table;
            (
                vec![outline::duplicate(document, table)],
                Caret::new(cell + copy, 0),
            )
        }
        TableAction::DeleteTable => delete_table(document, table),
        TableAction::Fill | TableAction::FitToPageWidth => return Some((Vec::new(), None)),
        TableAction::HeaderRow | TableAction::HeaderColumn => {
            let kind = document.blocks()[table].kind();
            let mut values = kind.table()?;
            match action == TableAction::HeaderRow {
                true => values.header_row = !values.header_row,
                false => values.header_column = !values.header_column,
            }
            let op = Op::SetKinds {
                block: document.blocks()[table].id(),
                from: vec![kind],
                to: vec![BlockKind::Table(values)],
            };
            return Some((vec![op], None));
        }
    };
    Some((ops, Some(caret)))
}

/// The ops of Backspace and Delete on `selection` when it is a range of cells that holds whole
/// rows or whole columns, and the caret after them: the same ops as Delete row and Delete column
/// in the menu. A range of whole rows and whole columns removes the table. `None` for a smaller
/// range, which only has its text cleared.
pub fn remove_whole(document: &Document, selection: Selection) -> Option<(Vec<Op>, Caret)> {
    let range = CellRange::of(document, selection)?;
    let (first, last) = (range.rows.0, range.rows.1);
    let whole_rows = range.columns == (0, columns_of(document, first) - 1);
    let whole_columns = rows_of(document, range.table).next() == Some(first)
        && rows_of(document, range.table).last() == Some(last);
    let action = match (whole_rows, whole_columns) {
        (true, _) => TableAction::DeleteRow,
        (false, true) => TableAction::DeleteColumn,
        (false, false) => return None,
    };
    let part = TablePart::Cell(selection.anchor.block);
    let (ops, caret) = edit(document, part, action, Some(selection))?;
    Some((ops, caret?))
}

/// The ops that remove table `table` with all its rows, and the caret after them: at the start
/// of the nearest block with text before the table, else after it. A page with only the table
/// gets an empty paragraph.
pub(super) fn delete_table(document: &Document, table: usize) -> (Vec<Op>, Caret) {
    let end = document.children_end(table);
    let caret = match document.text_block_before(table) {
        Some(before) => before,
        None => document
            .text_block_after(end - 1)
            .map_or(0, |after| after - (end - table)),
    };
    (outline::remove(document, table..end), Caret::new(caret, 0))
}
