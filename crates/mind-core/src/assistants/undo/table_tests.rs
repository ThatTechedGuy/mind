//! What: This file is responsible for the tests of Undo of a change to a table.
//! Why: the user can add a row or a column before Undo. The cells that come back must go to their old row and
//! under their old header.
//! How: random changes of an assistant and then of the user go through the real services. Each row and each
//! column has a name, thus the test knows the text that each cell must have after Undo.

use std::{collections::HashMap, env, fs};

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Document, Table};
use uuid::Uuid;

use crate::{AssistantsService, Database, PagesService};

type Rows = Vec<Vec<Block>>;

fn cell(text: &str) -> Block {
    Block::new(BlockId::new(), text.to_owned()).with_kind(BlockKind::CELL, 2)
}

/// A new row with the texts `texts`.
fn row(texts: impl Iterator<Item = String>) -> Vec<Block> {
    let row = Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, 1);
    [row]
        .into_iter()
        .chain(texts.map(|text| cell(&text)))
        .collect()
}

/// The text of each cell by the name of its row and its column. Each row must have the same number of cells.
fn by_name(page: &Document) -> HashMap<(String, String), String> {
    let mut rows: Vec<Vec<&str>> = Vec::new();
    for block in &page.blocks()[1..] {
        match rows.last_mut() {
            Some(row) if block.kind().is_cell() => row.push(block.text()),
            _ => {
                assert_eq!(block.kind(), BlockKind::TableRow);
                rows.push(Vec::new());
            }
        }
    }
    assert!(
        rows.iter().all(|row| row.len() == rows[0].len()),
        "{rows:?}"
    );
    let cells = rows.iter().flat_map(|row| {
        let name = |text: &str| text.to_owned();
        (rows[0].iter().zip(row))
            .map(move |(header, text)| ((name(row[0]), name(header)), name(text)))
    });
    let names: HashMap<_, _> = cells.collect();
    assert_eq!(
        names.len(),
        rows.len() * rows[0].len(),
        "a name is there two times: {rows:?}"
    );
    names
}

#[test]
fn undo_puts_each_cell_back_under_its_header() {
    let folder = env::temp_dir().join(format!("mind-undo-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    let assistants = AssistantsService::new(&db);
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let mut seed = 3_u64;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % n
    };
    for step in 0..400 {
        let table =
            Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Table(Table::NEW), 0);
        let page = |rows: &Rows| {
            Document::new(
                [&table]
                    .into_iter()
                    .chain(rows.iter().flatten())
                    .cloned()
                    .collect(),
            )
        };
        let (height, width) = (3 + below(3), 3 + below(3));
        let text = |at: usize, column: usize| match (at, column) {
            (0, column) => format!("H{column}"),
            (at, 0) => format!("R{at}"),
            (at, column) => format!("{at}/{column}"),
        };
        let mut rows: Rows = (0..height)
            .map(|at| row((0..width).map(|column| text(at, column))))
            .collect();
        let base = page(&rows);
        let id = block_on(user.add("Plan", vec!["x".into()])).unwrap();
        let first = block_on(user.open(id)).unwrap().1;
        block_on(user.save_merged(id, first, base.clone())).unwrap();

        // The first row and the first cell of a row have the names, thus they stay at their places.
        let (at, column) = (1 + below(height - 1), 2 + below(width - 1));
        match below(6) {
            0 => drop(rows.remove(at)),
            1 => rows.iter_mut().for_each(|row| drop(row.remove(column))),
            2 => rows.insert(at, row((0..width).map(|column| format!("theirs{column}")))),
            3 => rows
                .iter_mut()
                .for_each(|row| row.insert(column, cell("theirs"))),
            4 => {
                let to = 2 + below(width - 1);
                for row in &mut rows {
                    let cell = row.remove(column);
                    row.insert(to, cell);
                }
            }
            _ => {
                let old = rows.remove(at);
                rows.insert(1 + below(height - 1), old);
            }
        }
        let after = page(&rows);
        if after == base {
            continue;
        }
        block_on(claude.save_merged(id, base.clone(), after.clone())).unwrap();
        let (at, width) = (1 + below(rows.len() - 1), rows[0].len() - 1);
        let mut want = by_name(&base);
        let mine_at = 2 + below(width);
        match below(5) {
            0 => rows.insert(at, row((0..width).map(|column| format!("mine{column}")))),
            1 => {
                for (at, row) in rows.iter_mut().enumerate() {
                    row.insert(mine_at, cell(&format!("mine{at}")));
                }
            }
            2 => {
                for row in &mut rows {
                    let cell = row.remove(2);
                    row.push(cell);
                }
            }
            3 if width > 2 => {
                let header = rows[0].remove(2);
                rows[1..].iter_mut().for_each(|row| drop(row.remove(2)));
                want.retain(|(_, column), _| column != header.text());
            }
            _ => {
                let gone = rows.remove(at);
                want.retain(|(row, _), _| row != gone[1].text());
            }
        }
        block_on(user.save_merged(id, after, page(&rows))).unwrap();
        let mut mine = by_name(&page(&rows));
        mine.retain(|_, text| text.starts_with("mine"));
        let last = block_on(assistants.last_change()).unwrap().unwrap();
        block_on(assistants.undo(last)).unwrap();
        let now = by_name(&block_on(user.open(id)).unwrap().1);
        mine.retain(|(row, column), _| !row.contains("theirs") && !column.contains("theirs"));
        want.extend(mine);
        for (name, text) in want {
            assert_eq!(
                now.get(&name),
                Some(&text),
                "step {step}: {name:?} in {now:?}"
            );
        }
    }
    fs::remove_dir_all(folder).unwrap();
}
