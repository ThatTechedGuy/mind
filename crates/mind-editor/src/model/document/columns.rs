//! What: This file is responsible for the columns of a table in a document. It puts a cell into
//! each row, takes a cell out of each row, or moves a cell to another column in each row. It
//! also finds where a block goes after such a change.
//! Why: a column is one cell in each row, and the cells of a table are in the flat page. A new
//! column or a moved column must change the page in one pass, not in one op for each row (steps
//! 5.3 and 5.6 of Slice 5).
//! How: for a new or a removed column, the cells of the table leave the page in one drain, and
//! come back in one splice, with the new cells or without the old cells. A moved column turns
//! the cells of each row in place, with no copy. The place of a block in its row is 0 for the
//! row and 1 for its first cell. A view of the note that did not make the change asks
//! `index_after_column` or `index_after_column_move` for the new index of its caret.

use std::ops::Range;

use super::Document;
use crate::{Block, BlockKind};

impl Document {
    /// Puts `cells` into the rows of table `table`, one into each row, after the first `at`
    /// cells of the row. With `insert` false, it takes out the cell at column `at` of each row,
    /// and these are `cells`.
    pub(super) fn change_column(&mut self, table: usize, at: usize, cells: &[Block], insert: bool) {
        let end = self.children_end(table);
        let old: Vec<Block> = self.blocks.drain(table + 1..end).collect();
        let count = match insert {
            true => old.len() + cells.len(),
            false => old.len() - cells.len(),
        };
        let mut new = Vec::with_capacity(count);
        let mut cells = cells.iter();
        // The place of the block in its row: 0 for the row, and 1 for its first cell.
        let mut place = 0;
        for block in old {
            place = match block.kind() == BlockKind::TableRow {
                true => 0,
                false => place + 1,
            };
            if !insert && place == at + 1 {
                let removed = cells.next();
                debug_assert_eq!(removed, Some(&block));
                continue;
            }
            new.push(block);
            if insert && place == at {
                let cell = cells.next().expect("the op has one cell for each row");
                new.push(cell.clone());
            }
        }
        debug_assert!(cells.next().is_none(), "each row has the column of the op");
        self.blocks.splice(table + 1..table + 1, new);
    }

    /// Moves the cell at column `from` of each row of table `table` to column `to`. The cells
    /// between them move one place, and each row keeps its cells.
    pub(super) fn move_column(&mut self, table: usize, from: usize, to: usize) {
        for cells in self.row_cells(table).collect::<Vec<_>>() {
            let cells = &mut self.blocks[cells];
            match from < to {
                true => cells[from..=to].rotate_left(1),
                false => cells[to..=from].rotate_right(1),
            }
        }
    }

    /// The cell at column `column` of each row of table `table`, from the top. Each row has
    /// more than `column` cells.
    pub fn cells_at_column(&self, table: usize, column: usize) -> impl Iterator<Item = &Block> {
        self.row_cells(table)
            .map(move |cells| &self.blocks[cells.start + column])
    }

    /// The index range of the cells of each row of table `table`, from the top, in one pass
    /// over the table.
    fn row_cells(&self, table: usize) -> impl Iterator<Item = Range<usize>> + '_ {
        let end = self.children_end(table);
        let mut row = table + 1;
        std::iter::from_fn(move || {
            if row >= end {
                return None;
            }
            let cells = row + 1;
            let next = self.blocks[cells..end]
                .iter()
                .position(|block| block.kind() == BlockKind::TableRow)
                .map_or(end, |found| cells + found);
            row = next;
            Some(cells..next)
        })
    }

    /// The index of block `old` after `Op::MoveColumn` moved column `from` of table `table` to
    /// column `to`. The rows keep their places, thus only a cell can get a new index.
    pub fn index_after_column_move(
        &self,
        table: usize,
        (from, to): (usize, usize),
        old: usize,
    ) -> usize {
        if old <= table || old >= self.children_end(table) {
            return old;
        }
        // The walk back to the row goes past the cells of one row only.
        let row = self.blocks[..=old]
            .iter()
            .rposition(|block| block.kind() == BlockKind::TableRow)
            .expect("a block in a table comes after a row");
        let Some(column) = (old - row).checked_sub(1) else {
            return old;
        };
        let column = match column {
            column if column == from => to,
            column if from < column && column <= to => column - 1,
            column if to <= column && column < from => column + 1,
            column => column,
        };
        row + 1 + column
    }

    /// The index of block `old` after a change of column `at` of table `table`, which put in
    /// (`insert`) or took out `cells` cells. `self` is the document after the change. When the
    /// block went, it is the cell that has its column now, or the last cell of its row, and the
    /// result is `Err`. Else it is `Ok`.
    pub fn index_after_column(
        &self,
        table: usize,
        (at, cells, insert): (usize, usize, bool),
        old: usize,
    ) -> Result<usize, usize> {
        let end = self.children_end(table);
        if old <= table {
            return Ok(old);
        }
        let old_end = match insert {
            true => end - cells,
            false => end + cells,
        };
        if old >= old_end {
            return Ok(match insert {
                true => old + cells,
                false => old - cells,
            });
        }
        // The k-th row is the last row that starts at or before `old`. Each row before it got
        // or lost one cell, thus its old index is k away from its new index.
        let rows = (table + 1..end).filter(|&at| self.blocks[at].kind() == BlockKind::TableRow);
        let old_index = |(k, row): (usize, usize)| match insert {
            true => row - k,
            false => row + k,
        };
        let (k, row) = rows
            .enumerate()
            .take_while(|&found| old_index(found) <= old)
            .last()
            .unwrap_or((0, table + 1));
        let column = old_index((k, row)) + 1 + at;
        Ok(match (insert, old.cmp(&column)) {
            (true, ordering) => old + k + usize::from(ordering.is_ge()),
            (false, std::cmp::Ordering::Less) => old - k,
            (false, std::cmp::Ordering::Greater) => old - k - 1,
            (false, std::cmp::Ordering::Equal) => {
                return Err((row + 1 + at).min(self.children_end(row) - 1));
            }
        })
    }
}
