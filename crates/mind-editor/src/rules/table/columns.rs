//! What: This file is responsible for the columns in the table menu. It adds an empty column,
//! puts a copy of columns at their right, and removes columns. The widths of the columns move
//! with them.
//! Why: the user changes the columns of a table with the mouse (step 5.3 of Slice 5). A column
//! is one cell in each row, thus a new column of a table with 1,000 rows must still be fast.
//! How: one `InsertColumn` or `RemoveColumn` op changes all the rows in one pass, and one
//! `SetKinds` op moves the widths in the table block, when they change. A copy or a
//! removal of the columns of a range of cells is one op for each column. All the ops of an
//! action are one undo group. All the columns remove the table.

use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Table};

use super::{
    grid::{column_cells, columns_of, rows_of},
    make::cell,
    menu::delete_table,
};

/// The ops of a new empty column at column `at` of table `table`, with the width of a new
/// column, and the caret in its cell in row `row`.
pub(super) fn insert_column(
    document: &Document,
    (table, row): (usize, usize),
    at: usize,
) -> (Vec<Op>, Caret) {
    let blocks = document.blocks();
    let cells = rows_of(document, table)
        .map(|row| cell(String::new(), blocks[row].depth() + 1))
        .collect();
    insert(document, (table, row), at, vec![(cells, Table::NEW_WIDTH)])
}

/// The ops that put a copy of the columns from column `first` to column `last` of table `table`
/// at their right, with their text and their widths, and the caret in the copy of the first in
/// row `row`.
pub(super) fn duplicate_columns(
    document: &Document,
    (table, row): (usize, usize),
    (first, last): (usize, usize),
) -> (Vec<Op>, Caret) {
    let blocks = document.blocks();
    let values = blocks[table].kind().table();
    let copy = |column| {
        let cells = column_cells(document, table, column)
            .into_iter()
            .map(|cell| {
                let cell = &blocks[cell];
                Block::new(BlockId::new(), cell.text().to_owned())
                    .with_spans(cell.spans().clone())
                    .with_kind(cell.kind(), cell.depth())
            })
            .collect();
        let width = values.and_then(|values| values.widths.get(column).copied());
        (cells, width.unwrap_or(Table::NEW_WIDTH))
    };
    let columns = (first..=last).map(copy).collect();
    insert(document, (table, row), last + 1, columns)
}

/// The ops that put `columns`, the cells and the width of each, at column `at` of table `table`,
/// and the caret in the first of them in row `row`.
fn insert(
    document: &Document,
    (table, row): (usize, usize),
    at: usize,
    columns: Vec<(Vec<Block>, u8)>,
) -> (Vec<Op>, Caret) {
    let new_widths: Vec<u8> = columns.iter().map(|(_, width)| *width).collect();
    let count = columns.len();
    let id = document.blocks()[table].id();
    let mut ops: Vec<_> = columns
        .into_iter()
        .zip(at..)
        .map(|((cells, _), at)| Op::InsertColumn {
            table: id,
            at,
            cells,
        })
        .collect();
    ops.extend(widths(document, table, |widths| {
        let at = at.min(widths.len());
        widths.splice(at..at, new_widths);
    }));
    // Each row above the row of the caret got `count` cells.
    let above = rows_of(document, table).take_while(|&r| r < row).count();
    (ops, Caret::new(row + above * count + 1 + at, 0))
}

/// The ops that remove the columns from column `first` to column `last` of table `table`, and
/// the caret in the cell of row `row` that takes the place of the first, or in the cell before
/// them at the end of the row. All the columns remove the table.
pub(super) fn delete_columns(
    document: &Document,
    (table, row): (usize, usize),
    (first, last): (usize, usize),
) -> (Vec<Op>, Caret) {
    debug_assert!(first <= last, "the columns are from left to right");
    let columns = columns_of(document, row);
    let count = last - first + 1;
    if count == columns {
        return delete_table(document, table);
    }
    let blocks = document.blocks();
    // From the right, thus each op finds its column at the same place as in `document`.
    let mut ops: Vec<_> = (first..=last)
        .rev()
        .map(|column| Op::RemoveColumn {
            table: blocks[table].id(),
            at: column,
            cells: column_cells(document, table, column)
                .into_iter()
                .map(|cell| blocks[cell].clone())
                .collect(),
        })
        .collect();
    ops.extend(widths(document, table, |widths| {
        let len = widths.len();
        widths.drain(first.min(len)..(last + 1).min(len));
    }));
    // Each row above the row of the caret lost `count` cells.
    let above = rows_of(document, table).take_while(|&r| r < row).count();
    let caret = row - above * count + 1 + first.min(columns - count - 1);
    (ops, Caret::new(caret, 0))
}

/// The op that gives table `table` the widths that `change` makes from its widths, or `None`
/// when they stay the same. A width that goes past the last kept width is lost, and a kept
/// width with no value gets the width of a new column.
pub(super) fn widths(
    document: &Document,
    table: usize,
    change: impl FnOnce(&mut Vec<u8>),
) -> Option<Op> {
    let block = &document.blocks()[table];
    let old = block.kind().table()?;
    let mut widths = old.widths.to_vec();
    change(&mut widths);
    widths.resize(Table::COLUMNS, Table::NEW_WIDTH);
    let mut new = old;
    new.widths.copy_from_slice(&widths);
    (new != old).then(|| Op::SetKinds {
        block: block.id(),
        from: vec![block.kind()],
        to: vec![BlockKind::Table(new)],
    })
}
