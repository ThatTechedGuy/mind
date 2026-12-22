//! What: This file is responsible for the grid of a table. It finds the row of a cell, the rows of
//! a table, the cells of a column, and the cell in the same column of the row above or below. It
//! also counts the columns, and makes the op of a new row.
//! Why: the keys of a cell move as in a spreadsheet (decision 2 of Slice 5): Enter and the arrows
//! go up and down a column, and Tab and Enter add a row after the last row. The Mac app and the
//! iPhone app must find the same cells.
//! How: a row is a `TableRow` block, and its cells are the blocks after it up to the next row.
//! Thus the column of a cell is its distance from its row, and each walk is short: it goes past
//! the cells of one row only.

use crate::{BlockKind, Document, Op};

use super::make::rows;

/// The index of the row of cell `cell`.
pub fn row_of(document: &Document, cell: usize) -> usize {
    let blocks = &document.blocks()[..cell];
    // A cell always comes after its row.
    blocks
        .iter()
        .rposition(|block| block.kind() == BlockKind::TableRow)
        .unwrap_or(0)
}

/// The number of cells of row `row`, which is the number of columns of its table.
pub fn columns_of(document: &Document, row: usize) -> usize {
    document.children_end(row) - row - 1
}

/// The indexes of the rows of table `table`, from the top.
pub fn rows_of(document: &Document, table: usize) -> impl Iterator<Item = usize> + '_ {
    let blocks = document.blocks();
    (table + 1..document.children_end(table)).filter(|&at| blocks[at].kind() == BlockKind::TableRow)
}

/// The indexes of the cells at column `column` of table `table`, one for each row, from the
/// top. Each row of a table has the same number of cells.
pub(super) fn column_cells(document: &Document, table: usize, column: usize) -> Vec<usize> {
    rows_of(document, table)
        .map(|row| row + 1 + column)
        .collect()
}

/// The cell in the same column of the row below cell `cell`, or of the row above when `down`
/// is false. A shorter row gives its last cell. `None` in the last row, or in the first row
/// when `down` is false.
pub fn cell_in_next_row(document: &Document, cell: usize, down: bool) -> Option<usize> {
    let blocks = document.blocks();
    let row = row_of(document, cell);
    let kind = |at: usize| blocks.get(at).map(|block| block.kind());
    let next = match down {
        true => {
            Some(document.children_end(row)).filter(|&at| kind(at) == Some(BlockKind::TableRow))
        }
        // The block before the row is the last cell of the row above, or the table block.
        false => row
            .checked_sub(1)
            .filter(|&at| kind(at).is_some_and(BlockKind::is_cell))
            .map(|before| row_of(document, before)),
    }?;
    let cells = next + 1..document.children_end(next);
    (!cells.is_empty()).then(|| (next + 1 + cell - row - 1).min(cells.end - 1))
}

/// The op that adds an empty row after the last row of table `table`, with as many cells as
/// that row, and the index of the new row.
pub fn add_row(document: &Document, table: usize) -> (Op, usize) {
    let end = document.children_end(table);
    let blocks = document.blocks();
    let last = row_of(document, end - 1);
    let new = rows(1, columns_of(document, last), blocks[last].depth());
    let op = Op::InsertBlocks {
        after: Some(blocks[end - 1].id()),
        blocks: new,
    };
    (op, end)
}
