//! What: This file is responsible for the columns in the table menu. It adds an empty column,
//! puts a copy of a column at its right, and removes a column. The widths of the columns move
//! with them.
//! Why: the user changes the columns of a table with the mouse (step 5.3 of Slice 5). A column
//! is one cell in each row, thus a new column of a table with 1,000 rows must still be fast.
//! How: one `InsertColumn` or `RemoveColumn` op changes all the rows in one pass, and one
//! `SetKinds` op moves the widths in the table block, when they change. Both are one undo
//! group. The last column removes the table.

use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Table};

use super::{
    grid::{column_cells, rows_of},
    menu::delete_table,
};

/// The ops of a new column at column `at` of table `table`, and the caret in its cell in row
/// `row`. The new column copies column `copy` with its text and its width, else it is empty
/// and has the width of a new column.
pub(super) fn insert_column(
    document: &Document,
    (table, row): (usize, usize),
    at: usize,
    copy: Option<usize>,
) -> (Vec<Op>, Caret) {
    let blocks = document.blocks();
    let cells = match copy {
        Some(column) => column_cells(document, table, column)
            .into_iter()
            .map(|cell| {
                let cell = &blocks[cell];
                Block::new(BlockId::new(), cell.text().to_owned())
                    .with_spans(cell.spans().clone())
                    .with_kind(cell.kind(), cell.depth())
            })
            .collect(),
        None => rows_of(document, table)
            .map(|row| {
                let depth = blocks[row].depth() + 1;
                Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, depth)
            })
            .collect(),
    };
    let width = copy.and_then(|column| {
        let values = blocks[table].kind().table()?;
        values.widths.get(column).copied()
    });
    let width = width.unwrap_or(Table::NEW_WIDTH);
    let mut ops = vec![Op::InsertColumn {
        table: blocks[table].id(),
        at,
        cells,
    }];
    ops.extend(widths(document, table, |widths| {
        widths.insert(at.min(widths.len()), width);
    }));
    // Each row above the row of the caret got one cell.
    let above = rows_of(document, table).take_while(|&r| r < row).count();
    (ops, Caret::new(row + above + 1 + at, 0))
}

/// The ops that remove column `column` of table `table`, and the caret in the cell of row
/// `row` that takes its place, or in the cell before it at the end of the row. The only column
/// removes the table.
pub(super) fn delete_column(
    document: &Document,
    (table, row): (usize, usize),
    column: usize,
) -> (Vec<Op>, Caret) {
    let columns = document.children_end(row) - row - 1;
    if columns == 1 {
        return delete_table(document, table);
    }
    let blocks = document.blocks();
    let cells = column_cells(document, table, column)
        .into_iter()
        .map(|cell| blocks[cell].clone())
        .collect();
    let mut ops = vec![Op::RemoveColumn {
        table: blocks[table].id(),
        at: column,
        cells,
    }];
    ops.extend(widths(document, table, |widths| {
        if column < widths.len() {
            widths.remove(column);
        }
    }));
    // Each row above the row of the caret lost one cell.
    let above = rows_of(document, table).take_while(|&r| r < row).count();
    let caret = row - above + 1 + column.min(columns - 2);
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
