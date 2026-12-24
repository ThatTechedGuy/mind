//! What: This file is responsible for the tests of the merge of two changes to one table.
//! Why: a wrong merge puts a value under the header of another column, and nobody sees it at once.
//! How: random changes of both sides. Each cell belongs to a column by name, and the merged table must have each
//! column at one place only. The text of a cell is a word that a test can find again.

use std::collections::{HashMap, HashSet};

use super::{merge, tests::Random, turn};
use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Selection, Table, table};

/// A new row of cells with the texts `texts`, at the depths of a table at the depth `depth`.
fn row(texts: &[&str], depth: u8) -> Vec<Block> {
    let block = |text: &str, kind, depth| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    };
    let cells = texts
        .iter()
        .map(|text| block(text, BlockKind::CELL, depth + 2));
    [block("", BlockKind::TableRow, depth + 1)]
        .into_iter()
        .chain(cells)
        .collect()
}

fn table_block() -> Block {
    Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Table(Table::NEW), 0)
}

/// The texts of each row of the table at block `table`.
fn texts(document: &Document, table: usize) -> Vec<Vec<&str>> {
    let rows = table::rows_of(document, table);
    rows.map(|row| {
        let cells = row + 1..document.children_end(row);
        cells.map(|cell| document.blocks()[cell].text()).collect()
    })
    .collect()
}

/// 10,000 random pairs of changes. Each side adds, removes, or moves a column or a row, writes in a cell, writes
/// below the table, or puts the table into a list. Each cell and row stays in the table, each row has the same
/// number of cells, and each column stays one column. The new words stay.
#[test]
fn a_merge_keeps_each_cell_in_its_column() {
    let mut random = Random(11);
    let (mut words, mut whole) = (0, 0);
    for _ in 0..10_000 {
        // The name of the column of each cell.
        let mut column_of: HashMap<BlockId, usize> = HashMap::new();
        let mut next_column = 0;
        let (rows, columns) = (2 + random.below(3), 2 + random.below(3));
        let mut table: Vec<Vec<Block>> = (0..rows).map(|_| row(&vec![""; columns], 0)).collect();
        for cells in &table {
            for (column, cell) in cells[1..].iter().enumerate() {
                column_of.insert(cell.id(), column);
            }
        }
        next_column += columns;
        let (top, end) = (
            vec![Block::new(BlockId::new(), "top".into()), table_block()],
            Block::new(BlockId::new(), "end".into()),
        );
        let page = |table: &[Vec<Block>], depth: u8, below: Option<&Block>| {
            let mut blocks = top.clone();
            blocks.extend(table.iter().flatten().cloned());
            let blocks = blocks.into_iter().enumerate().map(|(at, block)| {
                let (kind, own) = (block.kind(), block.depth());
                block.with_kind(kind, if at == 0 { 0 } else { own + depth })
            });
            let rest = below.into_iter().chain([&end]).cloned();
            Document::new(blocks.chain(rest).collect())
        };
        let base = page(&table, 0, None);
        let base_table = std::mem::take(&mut table);
        let mut side = || {
            let (mut table, mut depth, mut below) = (base_table.clone(), 0, None);
            let mut new = Vec::new();
            for _ in 0..1 + random.below(2) {
                words += 1;
                let word = format!("new{words}");
                let width = table[0].len();
                let (at, column) = (random.below(table.len()), 1 + random.below(width - 1));
                match random.below(8) {
                    0 => {
                        let mut texts = vec![""; width - 1];
                        texts[column - 1] = &word;
                        let cells = row(&texts, 0);
                        for (old, cell) in table[0][1..].iter().zip(&cells[1..]) {
                            let column = column_of[&old.id()];
                            column_of.insert(cell.id(), column);
                        }
                        table.insert(random.below(table.len() + 1), cells);
                    }
                    1 => {
                        let column = 1 + random.below(width);
                        for (at, cells) in table.iter_mut().enumerate() {
                            let cell = row(&[if at == 0 { &word } else { "" }], 0).remove(1);
                            column_of.insert(cell.id(), next_column);
                            cells.insert(column, cell);
                        }
                        next_column += 1;
                    }
                    2 if table.len() > 1 => drop(table.remove(at)),
                    3 if width > 2 => table
                        .iter_mut()
                        .for_each(|cells| drop(cells.remove(column))),
                    4 => {
                        let to = 1 + random.below(width - 1);
                        for cells in &mut table {
                            let cell = cells.remove(column);
                            cells.insert(to, cell);
                        }
                    }
                    5 => {
                        let cells = table.remove(at);
                        table.insert(random.below(table.len() + 1), cells);
                    }
                    6 => {
                        depth = 1;
                        let new = Block::new(BlockId::new(), word.clone());
                        below = Some(new.with_kind(BlockKind::BulletItem, random.below(2) as u8));
                    }
                    _ => {
                        let old = &table[at][column];
                        table[at][column] =
                            Block::new(old.id(), word.clone()).with_kind(BlockKind::CELL, 2);
                    }
                }
                new.push(word);
            }
            (page(&table, depth, below.as_ref()), new)
        };
        let ((mine, my_words), (theirs, their_words)) = (side(), side());
        assert_eq!(merge(&base, &base, &theirs), theirs);
        assert_eq!(merge(&base, &mine, &base), mine);
        let merged = merge(&base, &mine, &theirs);
        for (document, words) in [(&mine, my_words), (&theirs, their_words)] {
            for word in words {
                let has = |document: &Document| {
                    let mut blocks = document.blocks().iter();
                    blocks.any(|block| block.text().split(' ').any(|own| own == word))
                };
                assert!(!has(document) || has(&merged), "{word} went");
            }
        }
        let is_part = |block: &Block| block.kind().is_table();
        // Each side can remove one of two rows. Then no table stays.
        let Some(table) = merged.blocks().iter().position(is_part) else {
            continue;
        };
        whole += 1;
        let end = merged.children_end(table);
        assert!(merged.blocks()[table..end].iter().all(is_part));
        assert!(!merged.blocks()[end..].iter().any(is_part));
        let mut place_of: HashMap<usize, usize> = HashMap::new();
        let mut widths = HashSet::new();
        for row in table::rows_of(&merged, table) {
            let cells = row + 1..merged.children_end(row);
            widths.insert(cells.len());
            let mut names = HashSet::new();
            for (place, cell) in cells.enumerate() {
                // A cell that the merge made has no name.
                if let Some(&column) = column_of.get(&merged.blocks()[cell].id()) {
                    assert_eq!(*place_of.entry(column).or_insert(place), place);
                    assert!(names.insert(column));
                }
            }
        }
        assert_eq!(widths.len(), 1);
        let places: HashSet<_> = place_of.values().collect();
        assert_eq!(places.len(), place_of.len(), "two columns are at one place");
    }
    assert!(whole > 9_000);
}

/// Undo of a removed column, and Undo of a new one, after the user added the row "Cy". A column that comes back
/// is empty in the new row. A column in which the user wrote stays with all its cells.
#[test]
fn undo_of_a_column_keeps_the_new_row_of_the_user() {
    let table = table_block();
    let page = |rows: &[&[Block]]| {
        Document::new(
            [std::slice::from_ref(&table)]
                .iter()
                .chain(rows)
                .copied()
                .flatten()
                .cloned()
                .collect(),
        )
    };
    let full = [["Name", "Price", "City"], ["Ann", "5", "Rome"]].map(|texts| row(&texts, 0));
    let short = full.clone().map(|mut row| {
        row.remove(2);
        row
    });
    let cy = row(&["Cy", "Oslo"], 0);
    let [after, before] = [&short, &full].map(|rows| page(&[&rows[0], &rows[1]]));
    let undone = merge(&after, &page(&[&short[0], &short[1], &cy]), &before);
    assert_eq!(
        texts(&undone, 0),
        [
            ["Name", "Price", "City"],
            ["Ann", "5", "Rome"],
            ["Cy", "", "Oslo"]
        ]
    );
    for (price, want) in [
        (
            "",
            vec![
                vec!["Name", "City"],
                vec!["Ann", "Rome"],
                vec!["Cy", "Oslo"],
            ],
        ),
        (
            "7",
            vec![
                vec!["Name", "Price", "City"],
                vec!["Ann", "5", "Rome"],
                vec!["Cy", "7", "Oslo"],
            ],
        ),
    ] {
        let cy = row(&["Cy", price, "Oslo"], 0);
        let [after, before] = [&full, &short].map(|rows| page(&[&rows[0], &rows[1]]));
        let mine = page(&[&full[0], &full[1], &cy]);
        assert_eq!(texts(&merge(&after, &mine, &before), 0), want);
    }
}

/// The user adds an empty column, and an assistant removes a row. The row goes. With a word in the new cell of
/// that row, it stays.
#[test]
fn an_empty_new_column_does_not_keep_a_removed_row() {
    let (table, rows) = (
        table_block(),
        [["Name"], ["Ann"], ["Bob"]].map(|texts| row(&texts, 0)),
    );
    let page = |rows: &[Vec<Block>]| {
        let blocks = std::iter::once(&table).chain(rows.iter().flatten());
        Document::new(blocks.cloned().collect())
    };
    let wide = |text: &str| {
        let texts = ["", "", text];
        let rows = rows.iter().zip(texts);
        rows.map(|(old, text)| [old.clone(), row(&[text], 0).split_off(1)].concat())
            .collect::<Vec<_>>()
    };
    for (text, want) in [
        ("", vec![["Name", ""], ["Ann", ""]]),
        ("x", vec![["Name", ""], ["Ann", ""], ["Bob", "x"]]),
    ] {
        let merged = merge(&page(&rows), &page(&wide(text)), &page(&rows[..2]));
        assert_eq!(texts(&merged, 0), want);
    }
}

/// Only an assistant changed the page. It exchanged two cells of one row, and the page stays as the assistant wrote
/// it.
#[test]
fn a_change_of_one_side_can_move_a_cell_to_another_column() {
    let (table, top) = (table_block(), row(&["a", "b"], 0));
    let cells = row(&["c", "d"], 0);
    let page = |cells: &[&Block]| {
        let blocks = std::iter::once(&table)
            .chain(&top)
            .chain(cells.iter().copied());
        Document::new(blocks.cloned().collect())
    };
    let base = page(&[&cells[0], &cells[1], &cells[2]]);
    let new = page(&[&cells[0], &cells[2], &cells[1]]);
    assert_eq!(merge(&base, &base, &new), new);
    assert_eq!(merge(&base, &new, &base), new);
}

/// An assistant removes the first column, or the only text after a divider. The caret was there, and it goes to a
/// block that shows text. A selection with one end there does not become a selection of other cells.
#[test]
fn the_caret_stays_in_a_block_that_shows_text() {
    let mut blocks = vec![table_block()];
    for texts in [["a", "b"], ["c", "d"], ["e", "f"]] {
        blocks.extend(row(&texts, 0));
    }
    let table = Document::new(blocks.clone());
    let after = |old: &Document, blocks: Vec<Block>, selection: Selection| {
        let new = Document::new(blocks);
        let selection = selection.after_turn(old, &turn(old, &new), &new);
        (
            new.blocks()[selection.head.block].text().to_owned(),
            selection.is_empty(),
        )
    };
    let mut narrow = blocks.clone();
    for cell in [8, 5, 2] {
        narrow.remove(cell);
    }
    let caret = Selection::caret(Caret::new(5, 0));
    assert_eq!(after(&table, narrow, caret), ("b".into(), true));
    let two_rows = Selection {
        anchor: Caret::new(5, 0),
        head: Caret::new(9, 0),
    };
    let mut short = blocks.clone();
    short.drain(4..7);
    assert_eq!(after(&table, short, two_rows), ("f".into(), true));

    let block = |text: &str, kind| Block::new(BlockId::new(), text.to_owned()).with_kind(kind, 0);
    let page = [
        block("one", BlockKind::Paragraph),
        block("", BlockKind::Divider),
        block("two", BlockKind::Paragraph),
    ];
    let caret = Selection::caret(Caret::new(2, 1));
    let old = Document::new(page.to_vec());
    assert_eq!(after(&old, page[..2].to_vec(), caret), ("one".into(), true));

    // ⌘Z in one view removes the last two blocks with two ops. Another view gets the ops when both are done.
    let short = Document::new(page[..1].to_vec());
    let op = Op::RemoveBlocks {
        after: Some(page[1].id()),
        blocks: vec![page[2].clone()],
    };
    assert_eq!(Caret::new(2, 1).after(&op, 2, &short), Caret::new(0, 0));
}

/// One side moves the table to another depth, and the other side adds a row in the middle and a list after the
/// table. The row stays at its place, and the list is not inside the table.
#[test]
fn a_table_at_a_new_depth_gets_the_new_blocks_of_the_other_side() {
    let (table, top_id) = (table_block(), BlockId::new());
    let [a, b, new] = ["a", "b", "new"].map(|text| row(&[text], 0));
    let [item, child] = [0, 1].map(|depth| {
        let block = Block::new(BlockId::new(), format!("item {depth}"));
        block.with_kind(BlockKind::BulletItem, depth)
    });
    // The page with the table at the depth `depth`, after a list item. The list after it is as deep.
    let page = |depth: u8, rows: &[&[Block]], after: &[&Block]| {
        let blocks = std::iter::once(&table).chain(rows.iter().copied().flatten());
        let blocks = blocks.chain(after.iter().copied()).map(|block| {
            let (kind, own) = (block.kind(), block.depth());
            block.clone().with_kind(kind, own + depth)
        });
        let top = Block::new(top_id, "top".into()).with_kind(BlockKind::BulletItem, 0);
        Document::new(std::iter::once(top).chain(blocks).collect())
    };
    for (old, moved) in [(0, 1), (1, 0)] {
        let base = page(old, &[&a, &b], &[]);
        let mine = page(moved, &[&a, &b], &[]);
        let theirs = page(old, &[&a, &new, &b], &[&item, &child]);
        for merged in [merge(&base, &mine, &theirs), merge(&base, &theirs, &mine)] {
            assert_eq!(texts(&merged, 1), [["a"], ["new"], ["b"]]);
            let list = merged.blocks()[8..].iter().map(Block::depth);
            assert_eq!(list.collect::<Vec<_>>(), [0, 1]);
        }
    }
}
