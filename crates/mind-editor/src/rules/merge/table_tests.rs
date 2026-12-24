//! What: This file is responsible for the tests of the merge of two changes to one table.
//! Why: a wrong merge puts a value under the header of another column, and nobody sees it at once.
//! How: random changes of both sides. Each cell belongs to a column by name, and each table of the merged page must
//! have each column at one place only. The text of a cell is a word that a test can find again.

use std::collections::{HashMap, HashSet};

use super::{merge, tests::Random, try_merge, turn};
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
/// below the table, or puts the table into a list. The new words stay. The page has one table, or the tables of both
/// sides. Each table has only rows and cells, each row has the same number of cells, and each column is one column.
#[test]
fn a_merge_keeps_each_cell_in_its_column() {
    let mut random = Random(11);
    let (mut words, mut two) = (0, 0);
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
        let tables: Vec<usize> = (0..merged.blocks().len())
            .filter(|&at| merged.blocks()[at].kind().table().is_some())
            .collect();
        assert!((1..=2).contains(&tables.len()));
        assert!(tables.len() == 1 || try_merge(&base, &mine, &theirs).is_none());
        two += tables.len() - 1;
        let mut parts = 0;
        for table in tables {
            let end = merged.children_end(table);
            let is_part = |block: &Block| block.kind().is_table();
            assert!(merged.blocks()[table..end].iter().all(is_part));
            parts += end - table;
            let mut place_of: HashMap<usize, usize> = HashMap::new();
            let mut widths = HashSet::new();
            for row in table::rows_of(&merged, table) {
                let cells = row + 1..merged.children_end(row);
                widths.insert(cells.len());
                for (place, cell) in cells.enumerate() {
                    // A cell of the second table is a copy and has no name.
                    if let Some(&column) = column_of.get(&merged.blocks()[cell].id()) {
                        assert_eq!(*place_of.entry(column).or_insert(place), place);
                    }
                }
            }
            assert_eq!(widths.len(), 1);
            let places: HashSet<_> = place_of.values().collect();
            assert_eq!(places.len(), place_of.len(), "two columns are at one place");
        }
        let all = merged.blocks().iter();
        assert_eq!(all.filter(|block| block.kind().is_table()).count(), parts);
        let ids: HashSet<_> = merged.blocks().iter().map(Block::id).collect();
        assert_eq!(ids.len(), merged.blocks().len());
    }
    assert!(two > 1_000);
}

/// The user and an assistant write in two cells of one table: the table has both words. When one of them also adds or
/// removes a row or a column, both tables stay as they are, and Undo gets no page. A changed table stays when the
/// other side removed it.
#[test]
fn both_tables_stay_when_their_rows_or_columns_differ() {
    let (table, top) = (table_block(), Block::new(BlockId::new(), "top".into()));
    let page = |rows: &[Vec<Block>]| {
        let table = std::iter::once(&table).filter(|_| !rows.is_empty());
        let blocks = std::iter::once(&top)
            .chain(table)
            .chain(rows.iter().flatten());
        Document::new(blocks.cloned().collect())
    };
    let old = [["Name", "Pay"], ["Ann", "5"], ["Bob", "6"]].map(|texts| row(&texts, 0));
    let write = |rows: &[Vec<Block>], at: usize, text: &str| {
        let mut rows = rows.to_vec();
        rows[at][2] = Block::new(rows[at][2].id(), text.into()).with_kind(BlockKind::CELL, 2);
        rows
    };
    let base = page(&old);
    let mine = page(&write(&old, 1, "5 paid"));
    let one = try_merge(&base, &mine, &page(&write(&old, 2, "7"))).unwrap();
    assert_eq!(
        texts(&one, 1),
        [["Name", "Pay"], ["Ann", "5 paid"], ["Bob", "7"]]
    );

    let narrow: Vec<_> = old.iter().map(|row| row[..2].to_vec()).collect();
    let mut turned = old.to_vec();
    turned.swap(1, 2);
    for theirs in [&old[..2], &narrow, &turned] {
        let theirs = page(theirs);
        assert_eq!(try_merge(&base, &mine, &theirs), None);
        let both = merge(&base, &mine, &theirs);
        assert_eq!(both.blocks()[..11], *mine.blocks());
        assert_eq!(texts(&both, 1), texts(&mine, 1));
        assert_eq!(texts(&both, 11), texts(&theirs, 1));
        // The user writes above the table: the page has the words of the user and the table of the assistant.
        let typed = |page: &Document| {
            let mut blocks = page.blocks().to_vec();
            blocks[0] = Block::new(top.id(), "typed".into());
            Document::new(blocks)
        };
        let want = Some(typed(&theirs));
        assert_eq!(try_merge(&base, &typed(&base), &theirs), want);
        assert_eq!(try_merge(&base, &theirs, &typed(&base)), want);
    }
    let none = page(&[]);
    assert_eq!(merge(&base, &mine, &none), mine);
    assert_eq!(merge(&base, &none, &mine), mine);
    assert_eq!(try_merge(&base, &none, &mine), None);
}

/// The user moves a row to the second table, and an assistant moves it to the third one. Both rows stay, and each id is
/// there once: the ops of `turn` find a block by its id.
#[test]
fn a_row_that_both_moved_to_another_table_is_two_rows() {
    let tables = [(); 3].map(|()| [vec![table_block()], row(&["head"], 0)].concat());
    let moved = row(&["moved"], 0);
    let page = |at: usize| {
        let mut parts = tables.to_vec();
        parts[at].extend_from_slice(&moved);
        Document::new(parts.concat())
    };
    let (base, mine, theirs) = (page(0), page(1), page(2));
    let merged = merge(&base, &mine, &theirs);
    let ids: HashSet<_> = merged.blocks().iter().map(Block::id).collect();
    assert_eq!((merged.blocks().len(), ids.len()), (13, 13));
    for table in [3, 8] {
        assert_eq!(texts(&merged, table), [["head"], ["moved"]]);
    }
    let mut shown = mine.clone();
    for op in turn(&mine, &merged) {
        shown.apply(&op);
    }
    assert_eq!(shown, merged);
    assert_eq!(try_merge(&base, &mine, &theirs), None);
}

/// Undo puts "Hotel" back at its old depth, and the user moved the tabs above it. It does not go into the tabs
/// block, where no tab shows it. The same for a new block of one side between two tabs of the other side.
#[test]
fn a_block_does_not_go_into_the_tabs_outside_of_a_tab() {
    let block = |text: &str, kind, depth| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    };
    let tabs = [
        block("", BlockKind::Tabs { active: 0 }, 0),
        block("A", BlockKind::Tab, 1),
        block("a", BlockKind::Paragraph, 2),
        block("B", BlockKind::Tab, 1),
    ];
    let hotel = block("Hotel", BlockKind::BulletItem, 0);
    let one = block("one", BlockKind::Paragraph, 0);
    let deep = hotel.clone().with_kind(BlockKind::BulletItem, 1);
    let trip = block("Trip", BlockKind::BulletItem, 0);
    let page = |parts: &[&[Block]]| Document::new(parts.concat());
    let base = page(&[&[hotel.clone(), one.clone()], &tabs]);
    let mine = page(&[&tabs, &[hotel.clone(), one.clone()]]);
    let theirs = page(&[&[trip.clone(), deep.clone(), one.clone()], &tabs]);
    let merged = merge(&base, &mine, &theirs);
    let depth_of = |text: &str| {
        let mut blocks = merged.blocks().iter();
        blocks.find(|block| block.text() == text).unwrap().depth()
    };
    assert_eq!((depth_of("Hotel"), depth_of("B")), (0, 1));
    let end = merged.children_end(merged.index_of(tabs[0].id()).unwrap());
    let place = merged.index_of(hotel.id()).unwrap();
    let start = merged.index_of(tabs[0].id()).unwrap();
    assert!(!(start..end).contains(&place));

    // The page of one side has the block between the tabs, and its child goes out with it.
    let child = deep.clone().with_kind(BlockKind::BulletItem, 2);
    let child = Block::new(BlockId::new(), "child".into()).with_kind(child.kind(), 2);
    let broken = page(&[&tabs[..3], &[deep, child.clone()], &tabs[3..]]);
    let fixed = merge(&base, &base, &broken);
    let child = child.with_kind(BlockKind::BulletItem, 1);
    assert_eq!(fixed, page(&[&tabs, &[hotel, child]]));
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

/// One side moves the table to another depth, and the other side writes in a cell and adds a list after the table.
/// The word stays, and the list is not inside the table.
#[test]
fn a_table_at_a_new_depth_gets_the_new_blocks_of_the_other_side() {
    let (table, top_id) = (table_block(), BlockId::new());
    let [a, b] = ["a", "b"].map(|text| row(&[text], 0));
    let mut new = b.clone();
    new[1] = Block::new(b[1].id(), "new".into()).with_kind(BlockKind::CELL, 2);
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
        let theirs = page(old, &[&a, &new], &[&item, &child]);
        for merged in [merge(&base, &mine, &theirs), merge(&base, &theirs, &mine)] {
            assert_eq!(texts(&merged, 1), [["a"], ["new"]]);
            let list = merged.blocks()[6..].iter().map(Block::depth);
            assert_eq!(list.collect::<Vec<_>>(), [0, 1]);
        }
    }
}
