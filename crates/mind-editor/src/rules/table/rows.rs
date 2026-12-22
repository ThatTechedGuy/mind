//! What: This file is responsible for the rows in the table menu. It adds an empty row above or
//! below a row, puts a copy of rows below them, and removes rows.
//! Why: the user changes the rows of a table with the mouse (step 5.3 of Slice 5). The Mac app
//! and the iPhone app must make the same ops.
//! How: a row is a row block with its cells, thus each action is one op of whole blocks, and
//! one ⌘Z takes it back. The rows of a range of cells are one after the other, thus one op
//! copies or removes them. The caret goes into the cell of the same column in the row that came, or in
//! the row that takes the place of the removed rows. All the rows remove the table.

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

/// The ops that put a copy of the rows from row `first` to row `last` with their text below
/// them, and the caret in the cell at `column` of the copy of the first.
pub(super) fn duplicate_rows(
    document: &Document,
    (first, last): (usize, usize),
    column: usize,
) -> (Vec<Op>, Caret) {
    let end = document.children_end(last);
    let op = outline::copy_below(document, first..end);
    (vec![op], Caret::new(end + 1 + column, 0))
}

/// The ops that remove the rows from row `first` to row `last` of table `table`, and the caret
/// in the cell at `column` of the row below them, or else of the row above them. All the rows
/// remove the table.
pub(super) fn delete_rows(
    document: &Document,
    (table, (first, last)): (usize, (usize, usize)),
    column: usize,
) -> (Vec<Op>, Caret) {
    debug_assert!(first <= last, "the rows are in the order of the page");
    let end = document.children_end(last);
    if first == table + 1 && end == document.children_end(table) {
        return delete_table(document, table);
    }
    let blocks = document.blocks();
    // The rows are one after the other, thus one op removes them.
    let op = Op::RemoveBlocks {
        after: Some(blocks[first - 1].id()),
        blocks: blocks[first..end].to_vec(),
    };
    let caret = match cell_in_next_row(document, last + 1 + column, true) {
        // The row below moves up into the place of the removed rows.
        Some(below) => below - (end - first),
        None => cell_in_next_row(document, first + 1 + column, false)
            .expect("the table has another row"),
    };
    (vec![op], Caret::new(caret, 0))
}
