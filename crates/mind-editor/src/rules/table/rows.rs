//! What: This file is responsible for the rows in the table menu. It adds an empty row above or
//! below a row, puts a copy of a row below it, and removes a row.
//! Why: the user changes the rows of a table with the mouse (step 5.3 of Slice 5). The Mac app
//! and the iPhone app must make the same ops.
//! How: a row is a row block with its cells, thus each action is one op of whole blocks, and
//! one ⌘Z takes it back. The caret goes into the cell of the same column in the row that came,
//! or in the row that takes the place of a removed row. The last row removes the table.

use crate::{Caret, Document, Op, outline};

use super::{grid::cell_in_next_row, make::rows, menu::delete_table};

/// The ops of a new empty row above row `row`, or below it when `below` is true, and the caret
/// in its cell at `column`.
pub(super) fn insert_row(
    document: &Document,
    row: usize,
    below: bool,
    column: usize,
) -> (Vec<Op>, Caret) {
    let blocks = document.blocks();
    let end = document.children_end(row);
    let at = if below { end } else { row };
    let op = Op::InsertBlocks {
        // A row always comes after its table block or the last cell of the row above.
        after: Some(blocks[at - 1].id()),
        blocks: rows(1, end - row - 1, blocks[row].depth()),
    };
    (vec![op], Caret::new(at + 1 + column, 0))
}

/// The ops that put a copy of row `row` with its text below it, and the caret in the cell of
/// the copy at `column`.
pub(super) fn duplicate_row(document: &Document, row: usize, column: usize) -> (Vec<Op>, Caret) {
    let copy = document.children_end(row);
    let op = outline::duplicate(document, row);
    (vec![op], Caret::new(copy + 1 + column, 0))
}

/// The ops that remove row `row` of table `table`, and the caret in the cell at `column` of
/// the row below, or else of the row above. The only row removes the table.
pub(super) fn delete_row(
    document: &Document,
    (table, row): (usize, usize),
    column: usize,
) -> (Vec<Op>, Caret) {
    let end = document.children_end(row);
    if row == table + 1 && end == document.children_end(table) {
        return delete_table(document, table);
    }
    let blocks = document.blocks();
    let op = Op::RemoveBlocks {
        after: Some(blocks[row - 1].id()),
        blocks: blocks[row..end].to_vec(),
    };
    let cell = row + 1 + column;
    let caret = match cell_in_next_row(document, cell, true) {
        // The row below moves up into the place of the removed row.
        Some(below) => below - (end - row),
        None => cell_in_next_row(document, cell, false).expect("the table has another row"),
    };
    (vec![op], Caret::new(caret, 0))
}
