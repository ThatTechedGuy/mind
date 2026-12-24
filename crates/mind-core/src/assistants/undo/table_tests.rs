//! What: This file is responsible for the tests of Undo of a change to a table.
//! Why: the user can add a row or a column before Undo. A cell must not come back in another row or under another
//! header, and the text of the user must stay.
//! How: random changes of an assistant and then of the user go through the real services. Each row and each
//! column has a name, thus the test knows the text that each cell must have after Undo. When Undo cannot tell, it
//! must change nothing, and the page history must have the old page.

use std::{collections::HashMap, env, fs};

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Document, Table};
use uuid::Uuid;

use crate::{AssistantsService, Database, Error, HistoryService, PagesService};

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

/// Gives the cell `column` of the row `at` the text `text`.
fn write(rows: &mut Rows, at: usize, column: usize, text: &str) {
    let cell = &mut rows[at][column];
    *cell = Block::new(cell.id(), text.to_owned()).with_kind(BlockKind::CELL, 2);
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
    let (mut refused, mut undone) = (0, 0);
    for step in 0..600 {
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
        let what = below(8);
        match what {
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
            5 => {
                let old = rows.remove(at);
                rows.insert(1 + below(height - 1), old);
            }
            _ => write(&mut rows, at, column, "theirs"),
        }
        let after = page(&rows);
        if after == base {
            continue;
        }
        let (at, width) = (1 + below(rows.len() - 1), rows[0].len() - 1);
        let mut want = by_name(&base);
        let mine_at = 2 + below(width);
        match below(7) {
            0 => rows.insert(at, row((0..width).map(|column| format!("mine{column}")))),
            1 => {
                let is_empty = below(2) == 0;
                for (at, row) in rows.iter_mut().enumerate() {
                    let is_empty = is_empty && at > 0;
                    let text = if is_empty {
                        String::new()
                    } else {
                        format!("mine{at}")
                    };
                    row.insert(mine_at, cell(&text));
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
            4 => {
                let gone = rows.remove(at);
                want.retain(|(row, _), _| row != gone[1].text());
            }
            5 => write(&mut rows, at, mine_at.min(width), "mine"),
            _ => {}
        }
        // The blocks of the user are older than the change, and the app saves them after it.
        let ids = |page: &Document| page.blocks().iter().map(Block::id).collect::<Vec<_>>();
        let old_ids = ids(&base);
        block_on(claude.save_merged(id, base, after.clone())).unwrap();
        block_on(user.save_merged(id, after.clone(), page(&rows))).unwrap();
        let last = block_on(assistants.last_change()).unwrap().unwrap();
        let result = block_on(assistants.undo(last));
        let now = block_on(user.open(id)).unwrap().1;
        // Both changed the rows or the columns. The user can also move them back to their old places.
        let new_ids = ids(&page(&rows));
        let is_unclear = what < 6 && new_ids != ids(&after) && new_ids != old_ids;
        if let Err(error) = result {
            assert!(matches!(error, Error::TableChanged), "step {step}: {error}");
            assert!(what < 6 && page(&rows) != after, "step {step}");
            assert_eq!(now, page(&rows));
            assert_eq!(block_on(assistants.last_change()).unwrap(), Some(last));
            refused += 1;
            continue;
        }
        assert!(!is_unclear, "step {step}");
        undone += 1;
        let (mut mine, now) = (by_name(&page(&rows)), by_name(&now));
        mine.retain(|_, text| text.starts_with("mine"));
        let is_theirs =
            |(row, column): &(String, String)| row.contains("theirs") || column.contains("theirs");
        // What the assistant added goes, when the user wrote nothing in it.
        assert!(
            mine.keys().any(is_theirs) || !now.keys().any(is_theirs),
            "step {step}: {now:?}"
        );
        mine.retain(|name, _| !is_theirs(name));
        want.extend(mine);
        for (name, text) in want {
            let new = now.get(&name).unwrap();
            // Both can write in one cell, and then the text of the user is there with the old one.
            let is_both = new.contains("mine") && new.contains(&text);
            assert!(*new == text || is_both, "step {step}: {name:?} in {now:?}");
        }
    }
    assert!(refused > 200 && undone > 100, "{refused} {undone}");
    fs::remove_dir_all(folder).unwrap();
}

/// The user changes the page after an assistant changed a table or tabs in it, and then Undo. A row does not come
/// back without its table. When the user changed or removed that table, Undo changes nothing, and Restore in the
/// page history gives the old page.
#[test]
fn undo_leaves_no_loose_part_of_a_table() {
    let folder = env::temp_dir().join(format!("mind-undo-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    let (assistants, history) = (AssistantsService::new(&db), HistoryService::new(&db));
    let (user, claude) = (
        PagesService::new(&db),
        PagesService::new(&db.by("Claude Code")),
    );
    let table = |rows: [[&str; 2]; 3]| -> Vec<Block> {
        let table = BlockKind::Table(Table::NEW);
        let rows = rows.map(|texts| row(texts.into_iter().map(str::to_owned)));
        [Block::new(BlockId::new(), String::new()).with_kind(table, 0)]
            .into_iter()
            .chain(rows.into_iter().flatten())
            .collect()
    };
    let one = table([["A", "B"], ["a1", "b1"], ["a2", "b2"]]);
    let two = table([["K", "V"], ["k1", "v1"], ["k2", "v2"]]);
    let end = [Block::new(BlockId::new(), "end".into())];
    let new = [Block::new(BlockId::new(), "new".into())];
    let top = [Block::new(BlockId::new(), "top".into())];
    // The tables with no last row, with no first row, and with no second column.
    let short = &one[..7];
    let two_short = [&two[..4], &two[7..]].concat();
    let narrow = [&one[..3], &one[4..6], &one[7..9]].concat();
    let tabs = [
        ("", BlockKind::Tabs { active: 0 }, 0),
        ("one", BlockKind::Tab, 1),
        ("two", BlockKind::Tab, 1),
    ];
    let tabs = tabs.map(|(text, kind, depth)| {
        Block::new(BlockId::new(), text.to_owned()).with_kind(kind, depth)
    });
    let last_tab = [&tabs[..1], &tabs[2..]].concat();
    let deep = |blocks: &[Block]| -> Vec<Block> {
        let blocks = blocks.iter().cloned();
        blocks
            .map(|block| {
                let (kind, depth) = (block.kind(), block.depth() + 1);
                block.with_kind(kind, depth)
            })
            .collect()
    };
    // The page, the page of the assistant, the page of the user after it, and the page after Undo. It is empty when
    // Undo changes nothing.
    let cases: [[Vec<Block>; 4]; 11] = [
        [
            [&one, &end[..]].concat(),
            [short, &end].concat(),
            end.to_vec(),
            Vec::new(),
        ],
        [
            [&one, &two[..], &end].concat(),
            [&one, &two_short[..], &end].concat(),
            [&two_short, &one[..], &end].concat(),
            [&two, &one[..], &end].concat(),
        ],
        [
            [&one, &end[..]].concat(),
            [&narrow, &end[..]].concat(),
            [&narrow[..5], &end].concat(),
            Vec::new(),
        ],
        [
            [&one, &end[..]].concat(),
            [short, &end].concat(),
            [short, &new, &end].concat(),
            [&one, &new[..], &end].concat(),
        ],
        [
            [&top, &one[..], &end].concat(),
            [&top, &end[..]].concat(),
            [&top, &new[..], &end].concat(),
            [&top, &new[..], &one, &end].concat(),
        ],
        // A tab comes back in its tabs block, with a table in the page and with none.
        [
            [&one, &tabs[..], &end].concat(),
            [&one, &tabs[..2], &end].concat(),
            [&one, &end[..]].concat(),
            [&one, &last_tab[..], &end].concat(),
        ],
        [
            [&top, &tabs[..], &end].concat(),
            [&top, &tabs[..2], &end].concat(),
            [&top, &end[..]].concat(),
            [&top, &last_tab[..], &end].concat(),
        ],
        // The user puts a table at the place of the blocks that come back.
        [
            [&top, &tabs[..], &end].concat(),
            [&top, &end[..]].concat(),
            [&top, &one[..], &end].concat(),
            [&top, &one[..], &tabs, &end].concat(),
        ],
        // The user moves the block with the parts one level deeper. The part comes back at the new depth.
        [
            [&top, &one[..], &end].concat(),
            [&top, &narrow[..], &end].concat(),
            [&top, &deep(&narrow)[..], &end].concat(),
            [&top, &deep(&one)[..], &end].concat(),
        ],
        [
            [&top, &tabs[..], &end].concat(),
            [&top, &tabs[..2], &end].concat(),
            [&top, &deep(&tabs[..2])[..], &end].concat(),
            [&top, &deep(&tabs)[..], &end].concat(),
        ],
        // The parent goes, and its child is then at the top level.
        [
            end.to_vec(),
            [&top[..], &end].concat(),
            [&top[..], &deep(&end)].concat(),
            end.to_vec(),
        ],
    ];
    for (step, [base, theirs, mine, want]) in cases.into_iter().enumerate() {
        let [base, theirs, mine, want] = [base, theirs, mine, want].map(Document::new);
        let id = block_on(user.add("Plan", vec!["x".into()])).unwrap();
        let first = block_on(user.open(id)).unwrap().1;
        block_on(user.save_merged(id, first, base.clone())).unwrap();
        block_on(claude.save_merged(id, base.clone(), theirs.clone())).unwrap();
        block_on(user.save_merged(id, theirs, mine.clone())).unwrap();
        let last = block_on(assistants.last_change()).unwrap().unwrap();
        let result = block_on(assistants.undo(last));
        let mut now = block_on(user.open(id)).unwrap().1;
        let show = |page: &Document| -> Vec<_> {
            let blocks = page.blocks().iter();
            blocks
                .map(|block| (block.kind().code(), block.depth(), block.text().to_owned()))
                .collect()
        };
        if want.blocks().is_empty() {
            assert!(matches!(result, Err(Error::TableChanged)), "step {step}");
            assert_eq!(now, mine);
            // The last version is the page of the assistant, and the one before it the old page.
            let versions = block_on(history.list(id)).unwrap();
            let old = versions
                .iter()
                .filter_map(|version| version.id())
                .nth(1)
                .unwrap();
            now = block_on(history.restore(id, old)).unwrap().1;
            assert_eq!(show(&now), show(&base));
        } else {
            result.unwrap();
            assert_eq!(show(&now), show(&want), "step {step}");
        }
        // The next page has the same blocks, thus they leave this one.
        block_on(user.save_merged(
            id,
            now,
            Document::new(vec![Block::new(BlockId::new(), "x".into())]),
        ))
        .unwrap();
    }
    fs::remove_dir_all(folder).unwrap();
}
