//! What: This file is responsible for the columns of a table in a document. It puts a cell into
//! each row, or takes a cell out of each row. It also finds where a block goes after such a
//! change.
//! Why: a column is one cell in each row, and the cells of a table are in the flat page. A new
//! column must change the page in one pass, not in one op for each row (step 5.3 of Slice 5).
//! How: the cells of the table leave the page in one drain, and come back in one splice, with
//! the new cells or without the old cells. The place of a block in its row is 0 for the row and
//! 1 for its first cell. A view of the note that did not make the change asks
//! `index_after_column` for the new index of its caret.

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
