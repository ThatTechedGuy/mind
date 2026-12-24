//! What: This file is responsible for the tests of `edit` on a table, while the user changes the same table.
//! Why: many cells are equal or empty. A cell with the id of a cell in another column puts a value under the wrong
//! header after a merge, and nobody sees it at once.
//! How: random tables with few different values. The assistant changes the Markdown, and the user changes the
//! blocks. A table by name of row and column tells what each cell must have after the merge.

use std::collections::BTreeMap;

use mind_editor::{Block, BlockId, BlockKind, Document, Table, merge};

use super::super::{edit, write};

/// The rows with their cells. The first row has the headers, and the first cell of a row its name.
type Texts = Vec<Vec<String>>;

fn cell(text: &str) -> Block {
    Block::new(BlockId::new(), text.to_owned()).with_kind(BlockKind::CELL, 2)
}

fn row() -> Block {
    Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, 1)
}

/// The rows of the only table of `page`, each as the row block and its cells.
fn rows(page: &Document) -> Vec<Vec<Block>> {
    let mut rows: Vec<Vec<Block>> = Vec::new();
    for block in page.blocks() {
        match (block.kind(), rows.last_mut()) {
            (BlockKind::TableRow, _) => rows.push(vec![block.clone()]),
            (kind, Some(row)) if kind.is_cell() => row.push(block.clone()),
            _ => {}
        }
    }
    rows
}

fn texts(rows: &[Vec<Block>]) -> Texts {
    let texts = |row: &Vec<Block>| row[1..].iter().map(|cell| cell.text().to_owned()).collect();
    rows.iter().map(texts).collect()
}

/// The text of each cell by the name of its row and its column.
fn by_name(texts: &Texts) -> BTreeMap<(&str, &str), &str> {
    let rows = texts.iter().flat_map(|row| {
        let cells = row.iter().zip(&texts[0]);
        cells.map(|(text, header)| ((&*row[0], &**header), &**text))
    });
    let cells: BTreeMap<_, _> = rows.collect();
    assert_eq!(
        cells.len(),
        texts.len() * texts[0].len(),
        "a name is there two times: {texts:?}"
    );
    cells
}

/// Changes `table` in one way of eight. `make` gives a new cell, and `value` a random value.
fn change<T: Clone>(
    table: &mut Vec<Vec<T>>,
    first: usize,
    below: &mut impl FnMut(usize) -> usize,
    make: &mut impl FnMut(&str, Option<&T>) -> T,
    name: &str,
) {
    const VALUES: [&str; 4] = ["", "", "x", "5"];
    let (height, width) = (table.len(), table[0].len());
    let (at, column) = (1 + below(height - 1), first + 1 + below(width - first - 1));
    match below(8) {
        0 => {
            let new = 1 + below(height);
            let cells = (0..width).map(|column| match column {
                column if column < first => make("row", None),
                column if column == first => make(name, None),
                _ => make(VALUES[below(4)], None),
            });
            let cells = cells.collect();
            table.insert(new, cells);
        }
        1 => {
            let to = first + 1 + below(width - first);
            for (at, row) in table.iter_mut().enumerate() {
                let text = if at == 0 { name } else { VALUES[below(4)] };
                row.insert(to, make(text, None));
            }
        }
        2 if height > 2 => drop(table.remove(at)),
        3 if width > first + 2 => table.iter_mut().for_each(|row| drop(row.remove(column))),
        4 => {
            let to = first + 1 + below(width - first - 1);
            for row in table {
                let cell = row.remove(column);
                row.insert(to, cell);
            }
        }
        5 => {
            let row = table.remove(at);
            table.insert(1 + below(height - 1), row);
        }
        // A tick goes from one column to another one.
        6 => {
            let to = first + 1 + below(width - first - 1);
            let texts = [column, to].map(|column| table[at][column].clone());
            table[at][column] = make("", Some(&texts[0]));
            table[at][to] = make("x", Some(&texts[1]));
        }
        _ => {
            let old = table[at][column].clone();
            table[at][column] = make(VALUES[below(4)], Some(&old));
        }
    }
}

/// 5,000 random pairs of changes. Each cell has the text of the side that changed it. A row and a column that one
/// side removed go, when the other side wrote nothing in them.
#[test]
fn a_table_keeps_each_value_under_its_header() {
    let mut seed = 5_u64;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % n
    };
    for step in 0..5_000 {
        let (height, width) = (3 + below(3), 3 + below(3));
        let table = Block::new(BlockId::new(), String::new());
        let table = table.with_kind(
            BlockKind::Table(Table {
                header_row: true,
                ..Table::NEW
            }),
            0,
        );
        let page = |rows: &[Vec<Block>]| {
            Document::new(
                [&table]
                    .into_iter()
                    .chain(rows.iter().flatten())
                    .cloned()
                    .collect(),
            )
        };
        let mut blocks: Vec<Vec<Block>> = Vec::new();
        for at in 0..height {
            let cells = (0..width).map(|column| match (at, column) {
                (0, column) => cell(&format!("H{column}")),
                (at, 0) => cell(&format!("R{at}")),
                _ => cell(["", "", "x", "5"][below(4)]),
            });
            blocks.push([row()].into_iter().chain(cells).collect());
        }
        let base = page(&blocks);
        let old = texts(&blocks);
        let mut new = old.clone();
        change(
            &mut new,
            0,
            &mut below,
            &mut |text, _| text.to_owned(),
            "theirs",
        );
        let line = |row: &Vec<String>| format!("| {} |\n", row.join(" | "));
        let markdown =
            write(base.blocks()).replace(&old.iter().skip(1).map(line).collect::<String>(), "");
        assert!(markdown.contains("| ---"), "{markdown}");
        let markdown = format!(
            "{}|{}\n{}",
            line(&new[0]),
            " --- |".repeat(new[0].len()),
            new.iter().skip(1).map(line).collect::<String>()
        );
        let theirs = edit(&base, &markdown).unwrap();
        assert_eq!(texts(&rows(&theirs)), new);
        assert_eq!(merge(&base, &base, &theirs), theirs, "step {step}");

        let mut mine = blocks.clone();
        let mut make = |text: &str, old: Option<&Block>| match old {
            Some(old) => Block::new(old.id(), text.to_owned()).with_kind(old.kind(), 2),
            None if text == "row" => row(),
            None => cell(text),
        };
        change(&mut mine, 1, &mut below, &mut make, "mine");
        let my_texts = texts(&mine);
        let merged = texts(&rows(&merge(&base, &page(&mine), &theirs)));
        let [was, my_cells, their_cells, cells] = [&old, &my_texts, &new, &merged].map(by_name);
        let show = || {
            format!(
                "step {step}\nold {old:?}\nmine {my_texts:?}\ntheirs {new:?}\nmerged {merged:?}"
            )
        };
        for (name, text) in &cells {
            let (was, mine, theirs) = (was.get(name), my_cells.get(name), their_cells.get(name));
            // Both sides can write in one cell, and then both texts stay.
            if mine != was && theirs != was && mine.is_some() && theirs.is_some() {
                continue;
            }
            let want = if mine == was {
                theirs.or(mine)
            } else {
                mine.or(theirs)
            };
            assert_eq!(*text, *want.unwrap_or(&""), "{name:?} {}", show());
        }
        // What the two sides have is there.
        for (name, text) in my_cells.iter().chain(&their_cells) {
            let is_new = was.get(name) != Some(text);
            assert!(
                !is_new || text.is_empty() || cells.contains_key(name),
                "{name:?} {}",
                show()
            );
        }
    }
}

/// The columns and the rows that the assistant wrote again are the old ones, also when two columns have one header
/// or a row has a new name. The text of a new cell tells the old cell that it is.
#[test]
fn a_table_finds_its_old_columns_and_rows() {
    let page = |rows: &[&[&str]]| {
        let table = Table {
            header_row: true,
            ..Table::NEW
        };
        let table = Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Table(table), 0);
        let rows = rows.iter().flat_map(|texts| {
            [row()]
                .into_iter()
                .chain(texts.iter().map(|text| cell(text)))
        });
        Document::new([table].into_iter().chain(rows).collect())
    };
    let notes: &[&[&str]] = &[
        &["Item", "Note", "Note"],
        &["Rent", "old", "new"],
        &["Food", "past", "now"],
    ];
    let names: &[&[&str]] = &[
        &["Name", "Age", "City"],
        &["Bob", "20", "Paris"],
        &["Cy", "30", "Oslo"],
    ];
    let blank: &[&[&str]] = &[
        &["Name", "", "City"],
        &["Bob", "20", "Paris"],
        &["Cy", "30", "Oslo"],
    ];
    type Case<'a> = (
        &'a [&'a [&'a str]],
        &'a [&'a [&'a str]],
        &'a [(&'a str, &'a str)],
    );
    let cases: &[Case<'_>] = &[
        // The first of two equal headers goes.
        (
            notes,
            &[&["Item", "Note"], &["Rent", "new"], &["Food", "now"]],
            &[("new", "new"), ("now", "now")],
        ),
        // A new column with the same header comes before the two.
        (
            notes,
            &[
                &["Item", "Note", "Note", "Note"],
                &["Rent", "x", "old", "new"],
                &["Food", "y", "past", "now"],
            ],
            &[("x", ""), ("old", "old"), ("now", "now")],
        ),
        // The two columns change places.
        (
            notes,
            &[
                &["Item", "Note", "Note"],
                &["Rent", "new", "old"],
                &["Food", "now", "past"],
            ],
            &[("new", "new"), ("past", "past")],
        ),
        // One of the two gets new texts.
        (
            notes,
            &[
                &["Item", "Note", "Note"],
                &["Rent", "a", "new"],
                &["Food", "b", "now"],
            ],
            &[("a", "old"), ("now", "now")],
        ),
        // One of the two goes, and the other one gets new texts.
        (
            notes,
            &[&["Item", "Note"], &["Rent", "a"], &["Food", "b"]],
            &[("a", "old"), ("b", "past")],
        ),
        // One of the two gets a new name and new texts.
        (
            notes,
            &[
                &["Item", "Note", "Memo"],
                &["Rent", "old", "a"],
                &["Food", "past", "b"],
            ],
            &[("Memo", "Note"), ("a", "new"), ("past", "past")],
        ),
        // A row goes, and the one after it gets a new name.
        (
            names,
            &[&["Name", "Age", "City"], &["Cyd", "30", "Oslo"]],
            &[("Cyd", "Cy"), ("Oslo", "Oslo")],
        ),
        // A column goes, and another one gets a new name.
        (
            names,
            &[&["Name", "Town"], &["Bob", "Paris"], &["Cy", "Oslo"]],
            &[("Town", "City"), ("Paris", "Paris")],
        ),
        // A column goes from the left of one with no header.
        (
            blank,
            &[&["", "City"], &["20", "Paris"], &["31", "Oslo"]],
            &[("20", "20"), ("31", "30")],
        ),
    ];
    for (old, new, want) in cases {
        let base = page(old);
        let line = |row: &&[&str]| format!("| {} |\n", row.join(" | "));
        let rows: String = new[1..].iter().map(line).collect();
        let markdown = format!(
            "{}|{}\n{rows}",
            line(&new[0]),
            " --- |".repeat(new[0].len())
        );
        let edited = edit(&base, &markdown).unwrap();
        for (text, was) in *want {
            let cell = edited
                .blocks()
                .iter()
                .find(|block| block.text() == *text)
                .unwrap();
            let old = base.blocks().iter().find(|block| block.id() == cell.id());
            assert_eq!(old.map_or("", Block::text), *was, "{text} in {new:?}");
        }
    }
}
