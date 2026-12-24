//! What: This file is responsible for the tests of `edit` on a table, while the user changes the same table.
//! Why: many cells are equal or empty. A cell with the id of a cell in another column puts a value under the wrong
//! header after a merge, and nobody sees it at once.
//! How: random tables with few different values. The assistant changes the Markdown, and the user changes the
//! blocks. A table by name of row and column tells what each cell must have after the merge.

use std::collections::{BTreeMap, HashMap};

use mind_editor::{Block, BlockId, BlockKind, Document, Table, merge, try_merge};

use super::{super::edit, random::Random};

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

/// The name of the row and of the column of each cell.
fn names_of(rows: &[Vec<Block>]) -> HashMap<BlockId, (String, String)> {
    let cells = rows.iter().flat_map(|row| {
        row[1..].iter().zip(&rows[0][1..]).map(|(cell, header)| {
            (
                cell.id(),
                (row[1].text().to_owned(), header.text().to_owned()),
            )
        })
    });
    cells.collect()
}

/// 5,000 random pairs of changes. Each cell has the text of the side that changed it, or the page has the tables of
/// both sides as they are.
#[test]
fn a_table_keeps_each_value_under_its_header() {
    let mut random = Random(5);
    let mut below = |n| random.below(n);
    let mut two = 0;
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
        // An old cell or row keeps its names, thus a colour or a new text of the user stays under its header.
        let [was, now] = [&blocks, &rows(&theirs)].map(|rows| names_of(rows));
        for (id, name) in &now {
            assert!(
                was.get(id).is_none_or(|old| old == name),
                "step {step}: {new:?}"
            );
        }
        if try_merge(&base, &page(&mine), &theirs).is_none() {
            assert_eq!(merged, [my_texts, new].concat(), "step {step}");
            two += 1;
            continue;
        }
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
    assert!((1_000..4_500).contains(&two), "{two}");
}

/// A cell is the old one of its row and its column when only one old cell can be it. Else it is a new cell: "" is
/// then its old text. A new cell never has the id of a cell in another row or column.
#[test]
fn a_table_finds_its_old_columns_and_rows() {
    // A table in one line: "Name|Pay / Ann|5".
    let markdown = |table: &str| -> String {
        let mut lines: Vec<String> = table
            .split(" / ")
            .map(|row| format!("| {} |\n", row.replace('|', " | ")))
            .collect();
        lines.insert(
            1,
            format!(
                "|{}\n",
                "---|".repeat(table.split(" / ").next().unwrap().split('|').count())
            ),
        );
        lines.concat()
    };
    let notes = "Item|Note|Note / Rent|old|new / Food|past|now";
    let names = "Name|Age|City / Bob|20|Paris / Cy|30|Oslo";
    let blank = "Name||City / Bob|20|Paris / Cy|30|Oslo";
    let tasks = "Task|Status / Tea|Open / Cal Ann|Open / Rent|Open";
    let numbers = "No|Task|Who / 1|Tea|Sam / 2|Call|Bob";
    let ticks = "Done|Task / x|Tea / |Call";
    let shops = "Task|Status|Note / Milk|open|shop / Paint|done|wall / Read|done|book";
    let people = "Name|Age|City / Ann|10|Rome / Bob|20|Paris / Cy|30|Oslo / Di|40|Bern";
    let days = "Day|| / Mon|a|5 / Mon|b|6 / Mon|c|7";
    /// The old table, the new one, and the old text of some new cells.
    type Case<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);
    let cases: &[Case<'_>] = &[
        // The first of two equal headers goes.
        (
            notes,
            "Item|Note / Rent|new / Food|now",
            &[("new", "new"), ("now", "now")],
        ),
        // A new column with the same header comes before the two.
        (
            notes,
            "Item|Note|Note|Note / Rent|x|old|new / Food|y|past|now",
            &[("x", ""), ("old", "old"), ("now", "now")],
        ),
        // The two columns change places.
        (
            notes,
            "Item|Note|Note / Rent|new|old / Food|now|past",
            &[("new", ""), ("past", "")],
        ),
        // One of the two gets new texts.
        (
            notes,
            "Item|Note|Note / Rent|a|new / Food|b|now",
            &[("a", ""), ("now", "")],
        ),
        // One of the two goes, and the other one gets new texts.
        (
            notes,
            "Item|Note / Rent|a / Food|b",
            &[("a", ""), ("b", "")],
        ),
        // One of the two gets a new name and new texts.
        (
            notes,
            "Item|Note|Memo / Rent|old|a / Food|past|b",
            &[("Memo", ""), ("a", ""), ("past", "")],
        ),
        // A row goes, and the one after it gets a new name.
        (
            names,
            "Name|Age|City / Cyd|30|Oslo",
            &[("Name", "Name"), ("Cyd", ""), ("Oslo", "")],
        ),
        // A new row comes, and another one gets a new name. "Open" is in each row.
        (
            tasks,
            "Task|Status / Fly|Open / Tea|Open / Call Ann|Open / Rent|Open",
            &[("Fly", ""), ("Call Ann", "Cal Ann")],
        ),
        // Two rows get the number of each other.
        (
            numbers,
            "No|Task|Who / 2|Tea|Sam / 1|Call|Bob",
            &[("Tea", ""), ("Bob", ""), ("2", "")],
        ),
        (
            ticks,
            "Done|Task / |Tea / x|Call",
            &[("Tea", ""), ("Call", "")],
        ),
        // A row goes, and another one with one equal text comes.
        (
            shops,
            "Task|Status|Note / Paint|done|wall / Read|done|book / Call|open|phone",
            &[("phone", ""), ("wall", "wall")],
        ),
        // A row goes from a table with no headers.
        (
            "| / Ann|10 / Bob|20 / Cy|30",
            "| / Bob|20 / Cy|30",
            &[("Bob", "Bob"), ("30", "30")],
        ),
        // The same in a longer table: each column has more equal texts than the row has.
        (
            people,
            "Name|Age|City / Ann|10|Rome / Cyd|30|Oslo / Di|40|Bern",
            &[("Cyd", ""), ("Bern", "Bern")],
        ),
        // A row goes, and only the columns with no header tell the rows.
        (days, "Day|| / Mon|b|6 / Mon|c|7", &[("b", "b"), ("7", "7")]),
        // A new row on top, and each row gets a new number.
        (
            numbers,
            "No|Task|Who / 1|Fly|Di / 2|Tea|Sam / 3|Call|Bob",
            &[("No", "No"), ("Fly", ""), ("Tea", ""), ("Call", "")],
        ),
        // One cell gets a new text, and one row goes to the top.
        (
            people,
            "Name|Age|City / Di|40|Bern / Ann|10|Rome / Bob|21|Paris / Cy|30|Oslo",
            &[("40", "40"), ("21", "20"), ("Cy", "Cy")],
        ),
        // A header gets a new name.
        (
            names,
            "Name|Age|Town / Bob|20|Paris / Cy|30|Oslo",
            &[("Town", "City"), ("Oslo", "Oslo")],
        ),
        // A new column comes, and all the rows are new in it.
        (
            names,
            "Name|New|Age|City / Bob|x|20|Paris / Cy|y|30|Oslo",
            &[("x", ""), ("20", "20"), ("Oslo", "Oslo")],
        ),
        // Two columns next to each other get new names, and a new one comes at the end.
        (
            "A|B|C|D / 1|2|3|4",
            "A|X|Y|D|E / 1|2|3|4|5",
            &[("X", ""), ("Y", ""), ("D", "D")],
        ),
        // A column goes, and another one gets a new name.
        (
            names,
            "Name|Town / Bob|Paris / Cy|Oslo",
            &[("Town", ""), ("Paris", "")],
        ),
        // A column goes from the left of one with no header.
        (
            blank,
            "|City / 20|Paris / 31|Oslo",
            &[("20", ""), ("31", "")],
        ),
    ];
    for (old, new, want) in cases {
        let base = Document::new(super::super::read(&markdown(old)));
        let edited = edit(&base, &markdown(new)).unwrap();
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

/// The table above goes, the first of three rows with one name goes, or the rows get the opposite order. Each other
/// cell stays the same block.
#[test]
fn a_moved_or_removed_part_leaves_the_other_cells() {
    let tables: [&[[&str; 2]]; 2] = [
        &[["Day", "Pay"], ["Mon", "5"], ["Mon", "6"], ["Mon", "7"]],
        &[
            ["Name", "Age"],
            ["Ann", "5"],
            ["Bob", "6"],
            ["Cy", "7"],
            ["Di", "8"],
            ["Ed", "9"],
        ],
    ];
    let blocks = tables.iter().flat_map(|rows| {
        let table = Block::new(BlockId::new(), String::new());
        let rows = rows.iter().flat_map(|[a, b]| [row(), cell(a), cell(b)]);
        [table.with_kind(BlockKind::Table(Table::NEW), 0)]
            .into_iter()
            .chain(rows)
    });
    let old = Document::new(blocks.collect());
    let text = |rows: &[[&str; 2]]| -> String {
        let line = |[a, b]: &[&str; 2]| format!("| {a} | {b} |\n");
        let rest: String = rows[1..].iter().map(line).collect();
        format!("{}|---|---|\n{rest}\n", line(&rows[0]))
    };
    let mut turned = tables[1].to_vec();
    turned[1..].reverse();
    let two_days = [&tables[0][..1], &tables[0][2..]].concat();
    for (markdown, first) in [
        (text(tables[1]), 13),
        (text(&two_days) + &text(tables[1]), 0),
        (text(tables[0]) + &text(&turned), 0),
    ] {
        let new = edit(&old, &markdown).unwrap();
        for block in new.blocks().iter().filter(|block| block.kind().is_cell()) {
            let at = old.index_of(block.id()).expect("it is an old cell");
            assert!(at >= first, "{markdown}");
            assert_eq!(old.blocks()[at].text(), block.text(), "{markdown}");
        }
    }
}
