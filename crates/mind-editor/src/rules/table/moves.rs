//! What: This file is responsible for the drag of a row or a column of a table. It finds the gap
//! where a drop lands. It makes the op that moves the row or the column to that gap.
//! Why: the user moves a row or a column with its handle (step 5.6 of Slice 5). The Mac app and
//! the iPhone app must land a drop in the same gap and make the same ops.
//! How: a gap is a place between two rows or two columns. Gap 0 is before the first, and gap n
//! is after the last. The pointer lands in the gap before the first middle that is after it. A
//! row is a row block with its cells, thus one `MoveBlocks` op moves it, and the save writes
//! only its blocks. A column is one cell in each row, thus one `MoveColumn` op moves it in one
//! pass, and one `SetKinds` op moves its width. A drop in the gap on either side of the row or
//! the column changes nothing, thus it makes no op and no undo group.

use crate::{Document, Op, Table};

use super::{
    columns::widths,
    grid::{columns_of, rows_of},
};

/// The gap of a drop for a pointer at `at`, from the middles of the rows or of the columns, from
/// the top or from the left.
pub fn drop_gap(middles: impl IntoIterator<Item = f32>, at: f32) -> usize {
    middles
        .into_iter()
        .take_while(|&middle| middle <= at)
        .count()
}

/// The op that moves row `from` of table `table`, with its cells, to gap `gap`. `None` when the
/// row stays at its place, or when the table has no such row or gap.
pub fn move_row(document: &Document, table: usize, from: usize, gap: usize) -> Option<Op> {
    if gap == from || gap == from + 1 {
        return None;
    }
    let rows: Vec<usize> = rows_of(document, table).collect();
    let row = *rows.get(from)?;
    // The block before the gap: the table block, or the last cell of the row before the gap.
    let after = match gap {
        0 => table,
        gap => document.children_end(*rows.get(gap - 1)?) - 1,
    };
    let blocks = document.blocks();
    Some(Op::MoveBlocks {
        block: blocks[row].id(),
        count: document.children_end(row) - row,
        // A row always comes after its table block or the last cell of the row above.
        from: Some(blocks[row - 1].id()),
        after: Some(blocks[after].id()),
        by: 0,
    })
}

/// The ops that move column `from` of table `table`, with its width, to gap `gap`. `None` when
/// the column stays at its place, or when the table has no such column or gap.
pub fn move_column(document: &Document, table: usize, from: usize, gap: usize) -> Option<Vec<Op>> {
    // Each row has the same number of cells as the first row.
    let columns = columns_of(document, table + 1);
    if from >= columns || gap > columns || gap == from || gap == from + 1 {
        return None;
    }
    // The gap is between the old columns, and the moved column is not one of them.
    let to = if gap > from { gap - 1 } else { gap };
    let mut ops = vec![Op::MoveColumn {
        table: document.blocks()[table].id(),
        from,
        to,
    }];
    ops.extend(widths(document, table, |widths| {
        let width = match from < widths.len() {
            true => widths.remove(from),
            false => Table::NEW_WIDTH,
        };
        widths.insert(to.min(widths.len()), width);
    }));
    Some(ops)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{move_column, move_row};
    use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Table};

    /// Unit test: moves of random rows and columns to random gaps keep each cell in its row,
    /// move the width with its column, save only the moved blocks, move the carets with their
    /// blocks, and ⌘Z gives the old table back.
    #[test]
    fn moves_of_random_rows_and_columns_have_an_exact_undo() {
        let mut seed: u64 = 5;
        let mut random = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let block = |kind, depth| Block::new(BlockId::new(), String::new()).with_kind(kind, depth);
        let mut moves = 0;
        for _ in 0..400 {
            let (rows, columns) = (1 + random(8), 1 + random(6));
            let mut values = Table::NEW;
            values
                .widths
                .iter_mut()
                .enumerate()
                .for_each(|(at, w)| *w = at as u8);
            let mut blocks = vec![block(BlockKind::Table(values), 0)];
            for _ in 0..rows {
                blocks.push(block(BlockKind::TableRow, 1));
                blocks.extend((0..columns).map(|_| block(BlockKind::CELL, 2)));
            }
            blocks.push(block(BlockKind::Paragraph, 0));
            let before = Document::new(blocks);
            // The ids of the grid, by row: the row, then its cells.
            let grid = |d: &Document| -> Vec<Vec<BlockId>> {
                let ids: Vec<_> = d.blocks()[1..=rows * (columns + 1)]
                    .iter()
                    .map(Block::id)
                    .collect();
                ids.chunks(columns + 1).map(<[_]>::to_vec).collect()
            };
            let row = random(2) == 0;
            let (from, gap) = match row {
                true => (random(rows), random(rows + 1)),
                false => (random(columns), random(columns + 1)),
            };
            let ops = match row {
                true => move_row(&before, 0, from, gap).map(|op| vec![op]),
                false => move_column(&before, 0, from, gap),
            };
            let Some(ops) = ops else {
                assert!(
                    gap == from || gap == from + 1,
                    "only a gap next to it moves nothing"
                );
                continue;
            };
            moves += 1;
            let to = if gap > from { gap - 1 } else { gap };
            let mut after = before.clone();
            let changed: Vec<_> = ops.iter().map(|op| after.apply(op)).collect();

            // The grid that a move in a list gives.
            let mut want = grid(&before);
            match row {
                true => {
                    let moved = want.remove(from);
                    want.insert(to, moved);
                }
                false => want.iter_mut().for_each(|cells| {
                    let moved = cells.remove(1 + from);
                    cells.insert(1 + to, moved);
                }),
            }
            assert_eq!(grid(&after), want);
            let widths = after.blocks()[0].kind().table().unwrap().widths;
            if !row {
                let mut old: Vec<u8> = (0..columns as u8).collect();
                let moved = old.remove(from);
                old.insert(to, moved);
                assert_eq!(widths[..columns], old);
            }
            // The save gets the moved row with its cells, or the moved cell of each row.
            let mut saved = HashSet::new();
            for (op, &index) in ops.iter().zip(&changed) {
                if !matches!(op, Op::SetKinds { .. }) {
                    op.changed_blocks(&after, index, |id| _ = saved.insert(id));
                }
            }
            let moved: HashSet<_> = match row {
                true => want[to].iter().copied().collect(),
                false => want.iter().map(|cells| cells[1 + to]).collect(),
            };
            assert_eq!(saved, moved);
            // A caret of another view stays in its block.
            for old in 0..before.blocks().len() {
                let place = Caret::new(old, 0).after(&ops[0], changed[0], &after);
                assert_eq!(after.blocks()[place.block].id(), before.blocks()[old].id());
            }
            // ⌘Z gives the old table back.
            for op in ops.iter().rev() {
                after.apply(&op.inverse());
            }
            assert_eq!(after, before);
        }
        assert!(moves > 200, "most random gaps move the row or the column");
    }
}
