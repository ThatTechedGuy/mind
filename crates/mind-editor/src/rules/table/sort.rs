//! What: This file is responsible for the sort of a table. It puts the rows of a table in the
//! order of the text of one column, from A to Z or from Z to A, and gives the op and the caret
//! after it.
//! Why: the user sorts a table with its column menu (step 5.4 of Slice 5, decision 3). A sort
//! changes the order of the rows, thus ⌘Z gives the old order back. The Mac app and the iPhone
//! app must sort in the same way.
//! How: a number sorts as a number, and it comes before text. Text sorts with no regard to
//! capitals. An empty cell goes last, also from Z to A. Equal cells keep their order. The key
//! of each cell is made one time, thus a comparison allocates nothing. The header row stays
//! first when the table has one. The result is one `ReorderChildren` op, and no op when the
//! rows are in order already.

use std::cmp::Ordering;

use crate::{Caret, Document, Op};

use super::grid::rows_of;

/// What a cell holds, for the sort. The order of the variants is the order from A to Z.
#[derive(Debug, PartialEq)]
enum Key {
    /// A number, such as "42", "-1.5", or "1e3".
    Number(f64),
    /// Other text, with small letters.
    Text(String),
    /// No text, or only spaces. It goes last in both directions.
    Empty,
}

impl Key {
    /// The key of the text of a cell.
    fn of(text: &str) -> Self {
        let text = text.trim();
        if text.is_empty() {
            return Self::Empty;
        }
        // "inf" and "nan" are words for a person, not numbers.
        match text.parse::<f64>() {
            Ok(number) if number.is_finite() => Self::Number(number),
            // shortcut: small letters by Unicode, not by the rules of a language; use a
            // collation library if the order of accents must follow a language.
            _ => Self::Text(text.to_lowercase()),
        }
    }

    /// The order of two keys from A to Z, or from Z to A when `ascending` is false. An empty
    /// cell is after all other cells in both directions.
    fn compare(&self, other: &Self, ascending: bool) -> Ordering {
        let order = match (self, other) {
            (Self::Empty, Self::Empty) => return Ordering::Equal,
            (Self::Empty, _) => return Ordering::Greater,
            (_, Self::Empty) => return Ordering::Less,
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Number(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Number(_)) => Ordering::Greater,
        };
        match ascending {
            true => order,
            false => order.reverse(),
        }
    }
}

/// The ops that sort the rows of table `table` by column `column`, and the caret in the cell
/// that was at `column` of row `row`, which goes with its row. A header row stays first.
pub(super) fn sort_column(
    document: &Document,
    (table, row): (usize, usize),
    column: usize,
    ascending: bool,
) -> (Vec<Op>, Caret) {
    let blocks = document.blocks();
    let rows: Vec<usize> = rows_of(document, table).collect();
    let header = blocks[table].kind().table().is_some_and(|t| t.header_row);
    let first = usize::from(header);
    // One key for each row after the header, made one time.
    let keys: Vec<Key> = rows[first..]
        .iter()
        .map(|&row| Key::of(blocks[row + 1 + column].text()))
        .collect();
    // The old place of the row at each new place. The sort is stable, thus equal cells keep
    // their order, also from Z to A.
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order[first..].sort_by(|&a, &b| keys[a - first].compare(&keys[b - first], ascending));

    let old = rows.binary_search(&row).expect("the row is in the table");
    let new = order
        .iter()
        .position(|&at| at == old)
        .expect("each row has a place");
    // Each row has the same number of blocks: the row and its cells.
    let size = document.children_end(row) - row;
    let caret = Caret::new(table + 1 + new * size + 1 + column, 0);
    let in_order = order.iter().enumerate().all(|(new, &old)| new == old);
    let ops = match in_order {
        true => Vec::new(),
        false => vec![Op::ReorderChildren {
            parent: blocks[table].id(),
            order,
        }],
    };
    (ops, caret)
}

#[cfg(test)]
mod tests {
    use std::{cmp::Ordering, collections::HashSet};

    use super::super::{TableAction, TablePart, edit};
    use crate::{Block, BlockId, BlockKind, Caret, Document, Table};

    /// What a cell of the test holds, with its value from the test, not from the code.
    #[derive(Clone, Copy)]
    enum Cell {
        Number(f64),
        Text(&'static str),
        Empty,
    }

    /// Texts for the cells: numbers in some forms, words in small and big letters, a line
    /// break, text that looks like a number, and empty cells.
    const POOL: [(&str, Cell); 16] = [
        ("10", Cell::Number(10.)),
        ("9", Cell::Number(9.)),
        ("1e1", Cell::Number(10.)),
        (" 7 ", Cell::Number(7.)),
        ("-2.5", Cell::Number(-2.5)),
        ("apple", Cell::Text("apple")),
        ("Apple", Cell::Text("apple")),
        ("banana", Cell::Text("banana")),
        ("b\nc", Cell::Text("b\nc")),
        ("1,000", Cell::Text("1,000")),
        ("inf", Cell::Text("inf")),
        ("Zed", Cell::Text("zed")),
        ("é", Cell::Text("é")),
        ("10 apples", Cell::Text("10 apples")),
        ("", Cell::Empty),
        ("  ", Cell::Empty),
    ];

    /// The order of two cells from A to Z: numbers, then text. An empty cell is not compared.
    fn order(a: Cell, b: Cell) -> Ordering {
        match (a, b) {
            (Cell::Number(a), Cell::Number(b)) => a.partial_cmp(&b).unwrap(),
            (Cell::Text(a), Cell::Text(b)) => a.cmp(b),
            (Cell::Number(_), _) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }

    /// Unit test: a sort of random tables, with the header on or off, gives rows in the right
    /// order, keeps equal cells in their order, keeps the cells of each row together, saves
    /// only the rows that moved, moves the carets with their cells, and ⌘Z gives the old
    /// table back.
    #[test]
    fn a_sort_of_random_tables_orders_the_rows_and_has_an_exact_undo() {
        let mut seed: u64 = 11;
        let mut random = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        let mut sorted_cases = 0;
        for _ in 0..500 {
            let (rows, columns, header) = (1 + random(40), 1 + random(3), random(2) == 1);
            let mut values = Table::NEW;
            values.header_row = header;
            let mut blocks = vec![Block::new(BlockId::new(), String::new())];
            blocks[0] = blocks[0].clone().with_kind(BlockKind::Table(values), 0);
            // The pool index of each cell, by row.
            let mut picks = Vec::new();
            for _ in 0..rows {
                let row = Block::new(BlockId::new(), String::new());
                blocks.push(row.with_kind(BlockKind::TableRow, 1));
                picks.push(Vec::new());
                for _ in 0..columns {
                    let pick = random(POOL.len());
                    let cell = Block::new(BlockId::new(), POOL[pick].0.to_owned());
                    blocks.push(cell.with_kind(BlockKind::CELL, 2));
                    picks.last_mut().unwrap().push(pick);
                }
            }
            let before = Document::new(blocks);
            let (column, ascending) = (random(columns), random(2) == 0);
            let action = match ascending {
                true => TableAction::SortAscending,
                false => TableAction::SortDescending,
            };
            // The menu of the column opens on its cell in the first row.
            let part = TablePart::Column(2 + column);
            let (ops, caret) = edit(&before, part, action, None).unwrap();
            let mut after = before.clone();
            let changed: Vec<_> = ops.iter().map(|op| after.apply(op)).collect();

            // The page keeps its shape: the same kinds, in the same places.
            let shape = |d: &Document| -> Vec<_> {
                d.blocks().iter().map(|b| (b.kind(), b.depth())).collect()
            };
            assert_eq!(shape(&after), shape(&before));
            // Each row keeps its cells. The old row of each row, by its block.
            let old_rows: Vec<usize> = (0..rows).map(|row| 1 + row * (columns + 1)).collect();
            let old_row = |id| old_rows.iter().position(|&r| before.blocks()[r].id() == id);
            let mut seen = HashSet::new();
            let mut moved = Vec::new();
            for new in 0..rows {
                let at = 1 + new * (columns + 1);
                let old = old_row(after.blocks()[at].id()).expect("the row is an old row");
                assert!(seen.insert(old), "each row comes once");
                for cell in 1..=columns {
                    let want = before.blocks()[old_rows[old] + cell].id();
                    assert_eq!(after.blocks()[at + cell].id(), want);
                }
                moved.push(old);
            }
            // The header stays first.
            let first = usize::from(header);
            assert!(!header || moved[0] == 0);
            // Rows go in the order of the column: empty cells last, and for equal cells the
            // old order.
            let cell = |old: usize| POOL[picks[old][column]].1;
            for pair in moved[first..].windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let right = match (cell(a), cell(b)) {
                    (Cell::Empty, Cell::Empty) => a < b,
                    (Cell::Empty, _) => false,
                    (_, Cell::Empty) => true,
                    (x, y) => match (order(x, y), ascending) {
                        (Ordering::Equal, _) => a < b,
                        (Ordering::Less, true) | (Ordering::Greater, false) => true,
                        _ => false,
                    },
                };
                assert!(right, "rows {a} and {b}, ascending: {ascending}");
            }
            // The save gets the blocks of the rows that moved, and no other block.
            let mut saved = HashSet::new();
            for (op, &index) in ops.iter().zip(&changed) {
                op.changed_blocks(&after, index, |id| _ = saved.insert(id));
            }
            let moved_ids: HashSet<BlockId> = after
                .blocks()
                .iter()
                .zip(before.blocks())
                .filter(|(new, old)| new.id() != old.id())
                .map(|(new, _)| new.id())
                .collect();
            assert_eq!(saved, moved_ids);
            // The caret of the menu stays in its cell, and a caret of another view follows its
            // block.
            let first_cell = before.blocks()[2 + column].id();
            match ops.first() {
                None => assert_eq!(caret, Some(Caret::new(2 + column, 0))),
                Some(op) => {
                    sorted_cases += 1;
                    assert_eq!(after.blocks()[caret.unwrap().block].id(), first_cell);
                    for old in 0..before.blocks().len() {
                        let place = Caret::new(old, 0).after(op, changed[0], &after);
                        assert_eq!(after.blocks()[place.block].id(), before.blocks()[old].id());
                    }
                    // ⌘Z gives the old table back.
                    let mut undone = after.clone();
                    undone.apply(&op.inverse());
                    assert_eq!(undone, before);
                }
            }
        }
        assert!(sorted_cases > 100, "most random tables are not in order");
    }
}
