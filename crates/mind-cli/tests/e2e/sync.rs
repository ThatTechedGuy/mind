//! What: This file is responsible for testing that sync sees each change of the `mind` program.
//! Why: the program is another process with its own connection to the file. A change that sync misses stays
//! on one device for ever.
//! How: the app turns sync on, and the test forgets the marks, as after a send. Then random commands change
//! the notes. Each row that differs from a full copy from before must have a mark, and its kept values must
//! give the copy back. The test reads the file directly, with no code of sync.

use std::collections::BTreeMap;

use futures_executor::block_on;
use mind_core::SyncService;
use rusqlite::{Connection, types::Value};

use crate::{
    commands::PNG,
    program::{Home, all},
};

/// The tables that sync, with the columns of their keys.
const TABLES: [(&str, &[&str]); 8] = [
    ("person", &["id"]),
    ("page", &["id"]),
    ("asset", &["id"]),
    ("block", &["id"]),
    ("database_field", &["id"]),
    ("database_choice", &["id"]),
    ("database_view", &["id"]),
    ("field_value", &["field_id", "page_id"]),
];

/// The columns that stay on each device.
const LOCAL: [&str; 3] = ["opened_at", "links_title", "me"];

/// The values of each row by name, by table and key.
type Copy = BTreeMap<(String, String), BTreeMap<String, Value>>;

/// A full copy of the data that syncs, with no key columns.
fn copy(file: &Connection) -> Copy {
    let mut copy = Copy::new();
    for (table, keys) in TABLES {
        let key = keys
            .iter()
            .map(|key| format!("hex({key})"))
            .collect::<Vec<_>>();
        let sql = format!("SELECT {}, * FROM {table}", key.join(" || "));
        let mut rows = file.prepare(&sql).unwrap();
        let names: Vec<String> = rows.column_names().map(str::to_owned).collect();
        let mut rows = rows.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let values = (1..names.len())
                .filter(|&index| !LOCAL.contains(&names[index].as_str()))
                .filter(|&index| !keys.contains(&names[index].as_str()))
                .map(|index| (names[index].clone(), row.get(index).unwrap()));
            copy.insert((table.into(), row.get(0).unwrap()), values.collect());
        }
    }
    copy
}

/// Checks that each row that differs between `before` and `after` has a mark, and that the values of each
/// mark give the row of `before` back. A picture that no block uses goes from this device only.
#[track_caller]
fn check(file: &Connection, before: &Copy, after: &Copy) {
    let mut marks = file
        .prepare("SELECT kind, key, existed FROM sync_row")
        .unwrap();
    let marks = marks.query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)));
    let marks: BTreeMap<(String, String), bool> = marks.unwrap().map(Result::unwrap).collect();
    for key in before.keys().chain(after.keys()) {
        let (old, new) = (before.get(key), after.get(key));
        if old != new && !(key.0 == "asset" && new.is_none()) {
            assert!(marks.contains_key(key), "{key:?} changed with no mark");
        }
    }
    let mut cells = file
        .prepare("SELECT name, value FROM sync_cell WHERE kind = ?1 AND key = ?2")
        .unwrap();
    for (key, existed) in &marks {
        let agreed = existed.then(|| {
            let mut agreed = after.get(key).cloned().unwrap_or_default();
            let kept = cells.query_map((&key.0, &key.1), |row| Ok((row.get(0)?, row.get(1)?)));
            agreed.extend(kept.unwrap().map(Result::unwrap));
            agreed
        });
        assert_eq!(
            agreed.as_ref(),
            before.get(key),
            "the agreed version of {key:?}"
        );
    }
}

/// Random commands of the program, as an assistant gives them. Each change has a mark with the version from
/// before, and a change of a column that stays on the device has none.
#[test]
fn sync_sees_each_change_of_the_program() {
    let home = Home::new();
    block_on(SyncService::new(&home.db).turn_on()).unwrap();
    let plan = home.made(&["page", "new", "Plan", "--text", "one\n\ntwo\n\nthree"]);
    let trip = home.made(&["page", "new", "Trip", "--text", "tent"]);
    let db = home.made(&["database", "new", "Camping"]);
    let choices = ["--choices", "To buy", "--choices", "Done"];
    home.mind(&[&["field", "new", &db, "Is", "one choice"][..], &choices].concat());
    home.mind(&["field", "new", &db, "Price", "number"]);
    let tent = home.made(&["row", "new", &db, "Tent", "--values", "Is=Done"]);
    let picture = home.file("tent.png", PNG);
    home.mind(&["picture", "add", &plan, &picture]);
    let file = Connection::open(home.paths().database).unwrap();
    // As after a send: the other devices have all of it.
    file.execute_batch("DELETE FROM sync_cell; DELETE FROM sync_row;")
        .unwrap();
    let before = copy(&file);

    let mut seed = 11u64;
    let mut random = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let mut done = 0;
    for step in 0..40 {
        let page = [&plan, &trip][random(2)].as_str();
        // A page in the Trash has no blocks for the program.
        let list = home.run_with(&["block", "list", page, "--json"], "");
        let list: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap_or_default();
        let blocks = list
            .get("blocks")
            .map_or_else(Vec::new, |_| all(&list, "blocks", "id"));
        let block = blocks
            .get(random(blocks.len().max(1)))
            .cloned()
            .unwrap_or_default();
        let other = blocks
            .get(random(blocks.len().max(1)))
            .cloned()
            .unwrap_or_default();
        let title = ["Plan", "Goals", "Trip"][random(3)];
        let text = format!("line {step}");
        let price = format!("Price={}", random(4));
        let last = all(&home.json(&["change", "list"]), "changes", "id");
        let last = last.first().cloned().unwrap_or_default();
        let args: Vec<&str> = match random(16) {
            0 => vec!["page", "rename", page, title],
            1 => vec!["page", "icon", page, ["🌱", "📘"][random(2)]],
            2 => vec!["block", "add", page, &text, "--after", &block],
            3 => vec!["block", "edit", page, &block, &text],
            4 => vec!["block", "move", page, &block, "--before", &other],
            5 => vec!["block", "remove", page, &block],
            6 => vec![
                "page",
                "move",
                &trip,
                ["--inside", "--after"][random(2)],
                &plan,
            ],
            7 => vec!["page", "trash", &trip],
            8 => vec!["trash", "restore", &trip],
            9 => vec!["favourite", ["add", "remove"][random(2)], page],
            10 => vec!["row", "edit", &tent, "--values", &price],
            11 => vec!["row", "new", &db, title],
            12 => vec!["field", "edit", &db, "Price", "--name", "Cost"],
            13 => vec!["view", "new", &db, title],
            14 => vec!["page", "copy", page],
            _ => vec!["change", "undo", &last],
        };
        done += usize::from(home.run_with(&args, "").status.success());
    }
    assert!(done > 25, "only {done} commands worked");
    let after = copy(&file);
    assert_ne!(before, after);
    check(&file, &before, &after);
}
