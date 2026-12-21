//! What: This file is responsible for the drag of the corner of a table. It finds how many rows and
//! columns a drag adds. It makes the ops that add them.
//! Why: as in Notion, the user makes a table larger with one drag of its corner (step 5.6 of Slice
//! 5). The Mac app and the iPhone app must add the same rows and columns for the same drag.
//! How: a drag adds one row for each row height that the pointer goes below the corner, and one
//! column for each width of a new column that it goes to the right, from the half of each. A drag
//! back takes away only the rows and the columns that the same drag added. Thus a drag never
//! removes a row or a column that was in the table, and it cannot remove text. The view shows the
//! new rows and columns while the drag goes on, and the drop makes all the ops at one time: one
//! `InsertBlocks` op for the new rows, one `InsertColumn` op for each new column with a cell in
//! each row, and one `SetKinds` op for the widths of the new columns, as a paste does.

use crate::{Block, BlockId, BlockKind, Document, Op, Table};

use super::{columns::widths, make};

/// The number of rows or columns that a drag of the corner adds: one for each `step` that
/// `distance` goes past the corner, from the half of the step. A distance back gives 0.
pub fn added(distance: f32, step: f32) -> usize {
    (distance / step).round().max(0.) as usize
}

/// The ops that add `rows` empty rows below table `table`, and `columns` empty columns at its
/// right with the width of a new column. No op when both are 0.
pub fn grow(document: &Document, table: usize, (rows, columns): (usize, usize)) -> Vec<Op> {
    let blocks = document.blocks();
    let (first, end) = (table + 1, document.children_end(table));
    // Each row has the same number of cells as the first row.
    let width = document.children_end(first) - first - 1;
    let depth = blocks[first].depth();
    let mut ops = Vec::new();
    if rows > 0 {
        ops.push(Op::InsertBlocks {
            after: Some(blocks[end - 1].id()),
            blocks: make::rows(rows, width, depth),
        });
    }
    let height = (end - first) / (width + 1) + rows;
    for at in width..width + columns {
        let cell =
            || Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, depth + 1);
        ops.push(Op::InsertColumn {
            table: blocks[table].id(),
            at,
            cells: (0..height).map(|_| cell()).collect(),
        });
    }
    if columns > 0 {
        ops.extend(widths(document, table, |widths| {
            let at = width.min(widths.len());
            widths.splice(at..at, std::iter::repeat_n(Table::NEW_WIDTH, columns));
        }));
    }
    ops
}
