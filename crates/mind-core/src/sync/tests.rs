//! What: This file is responsible for the tests of the marks of sync, and for the steps that the other
//! tests of sync share.
//! Why: a change that sync does not see stays on one device for ever, and a mark that loses the agreed
//! version breaks the merge of step 4.
//! How: each test compares the rows that sync would send with a full copy of the data from before the
//! change. The copy reads the tables directly, thus it does not use the code under test.

use std::{collections::BTreeMap, env, fs, path::PathBuf};

use futures_executor::block_on;
use mind_editor::{Block, BlockId};
use rusqlite::{Connection, types::Value};
use uuid::Uuid;

use super::{
    SyncService,
    marks::key,
    random_tests::pictures,
    rows::{Change, Row, apply, mark_agreed, unsent},
    tables::{LOCAL, OBJECTS, TABLES},
};
use crate::{AssetsService, Database, Error, PagesService};

/// The values that sync of each row, by table and key.
pub(super) type FullCopy = BTreeMap<(&'static str, String), Vec<Value>>;

/// A temporary folder, which goes with this value.
pub(super) struct Folder(pub(super) PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A new database with sync on, its file, and its folder.
pub(super) fn open() -> (Folder, Database, Connection) {
    let folder = env::temp_dir().join(format!("mind-sync-{}", Uuid::now_v7()));
    let db = Database::open(folder.join("mind.db")).unwrap();
    block_on(SyncService::new(&db).turn_on()).unwrap();
    let file = Connection::open(folder.join("mind.db")).unwrap();
    (Folder(folder), db, file)
}

/// A full copy of the data that syncs.
pub(super) fn copy(file: &Connection) -> FullCopy {
    let mut copy = FullCopy::new();
    for table in TABLES {
        let sql = format!(
            "SELECT {}, {} FROM {}",
            key(table, None),
            table.values().join(", "),
            table.name
        );
        let mut rows = file.prepare(&sql).unwrap();
        let mut rows = rows.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let values = (1..=table.values().len()).map(|index| row.get(index).unwrap());
            copy.insert((table.name, row.get(0).unwrap()), values.collect());
        }
    }
    copy
}

/// All the rows that sync would send.
pub(super) fn all_unsent(db: &Database) -> Vec<Change> {
    block_on(db.write(|db: &Connection| Ok(unsent(db, usize::MAX)?))).unwrap()
}

/// Sends all the rows, and the other devices take them.
pub(super) fn agree_all(db: &Database) {
    let rows: Vec<Row> = all_unsent(db)
        .into_iter()
        .map(|change| change.row)
        .collect();
    block_on(db.write(move |db: &Connection| Ok(mark_agreed(db, &rows)?))).unwrap();
    assert_eq!(all_unsent(db), []);
}

/// Checks that sync sends exactly the rows that differ between `before` and `after`, with their values of
/// `after`, and with the agreed versions of `before`. A picture that went stays on the other devices.
#[track_caller]
pub(super) fn check(db: &Database, before: &FullCopy, after: &FullCopy) {
    let found: BTreeMap<_, _> = all_unsent(db)
        .into_iter()
        .map(|change| {
            let row = change.row;
            ((row.table.name, row.key), (row.values, change.agreed))
        })
        .collect();
    let mut wanted = BTreeMap::new();
    for key in before.keys().chain(after.keys()) {
        let (old, new) = (before.get(key), after.get(key));
        if old != new && !(key.0 == "asset" && new.is_none()) {
            wanted.insert(key.clone(), (new.cloned(), old.cloned()));
        }
    }
    assert_eq!(found, wanted);
}

/// The rows of `copy`, for another device.
pub(super) fn rows(copy: &FullCopy) -> Vec<Row> {
    let table = |name| TABLES.iter().find(|table| table.name == name).unwrap();
    let rows = copy.iter().map(|((name, key), values)| Row {
        table: table(*name),
        key: key.clone(),
        values: Some(values.clone()),
    });
    rows.collect()
}

/// A second device that has the data of `file`, which the devices agree on.
pub(super) fn second(file: &Connection) -> (Folder, Database, Connection) {
    let (folder, db, other) = open();
    pictures(file, &db);
    let first = rows(&copy(file));
    block_on(db.write(move |db: &Connection| Ok(apply(db, &first)?))).unwrap();
    (folder, db, other)
}

/// Sends the unsent rows of `from`, whose file is `file`, to `to`.
pub(super) fn send(from: &Database, file: &Connection, to: &Database) {
    pictures(file, to);
    let sent: Vec<Row> = all_unsent(from)
        .into_iter()
        .map(|change| change.row)
        .collect();
    let here = sent.clone();
    block_on(from.write(move |db: &Connection| Ok(mark_agreed(db, &here)?))).unwrap();
    block_on(to.write(move |db: &Connection| Ok(apply(db, &sent)?))).unwrap();
}

/// The data of `file` with no person, because each device has its own.
pub(super) fn without_people(file: &Connection) -> FullCopy {
    let mut data = copy(file);
    data.retain(|key, _| key.0 != "person");
    data
}

/// The value of `column` of each row of `table`, by key.
fn column(file: &Connection, table: &str, column: &str) -> BTreeMap<String, Value> {
    let sql = format!("SELECT hex(id), {column} FROM {table}");
    let mut rows = file.prepare(&sql).unwrap();
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

/// Each table and each column of the file syncs, goes as an object of its own, or stays on this device, and
/// a column that stays has a value for a row that comes from another device.
#[test]
fn each_table_and_column_is_synced_or_local() {
    let (_folder, _db, file) = open();
    let names = |sql: &str| -> Vec<String> {
        let mut rows = file.prepare(sql).unwrap();
        let names = rows.query_map([], |row| row.get(0)).unwrap();
        names.map(Result::unwrap).collect()
    };
    let tables =
        names("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'");
    let mut known: Vec<String> = Vec::new();
    for name in &tables {
        known.push(name.clone());
        let Some(table) = TABLES.iter().find(|table| table.name == name) else {
            assert!(
                LOCAL.contains(&name.as_str()),
                "choose whether the table {name} syncs"
            );
            continue;
        };
        let sql = format!(
            "SELECT name, \"notnull\" = 0 OR dflt_value IS NOT NULL FROM pragma_table_info('{name}')"
        );
        let mut columns = file.prepare(&sql).unwrap();
        let columns = columns.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        });
        for (column, has_value) in columns.unwrap().map(Result::unwrap) {
            let local = format!("{name}.{column}");
            if OBJECTS.contains(&local.as_str()) {
                known.push(local);
            } else if !table.columns.contains(&column.as_str()) {
                assert!(
                    LOCAL.contains(&local.as_str()),
                    "choose whether {local} syncs"
                );
                assert!(
                    has_value,
                    "{local} needs a default for the rows of another device"
                );
                known.push(local);
            }
        }
    }
    for name in LOCAL.iter().chain(OBJECTS) {
        assert!(
            known.iter().any(|known| known == name),
            "{name} is not in the file"
        );
    }
    for table in TABLES {
        for column in table.columns {
            let sql = format!("SELECT {column} FROM {} LIMIT 0", table.name);
            file.prepare(&sql).unwrap();
        }
    }
}

/// With sync off, the file has no triggers of sync, and a change leaves no mark. Turning sync on marks
/// all the rows as new, and only the user can do it.
#[test]
fn turning_sync_on_marks_everything_and_off_marks_nothing() {
    let (_folder, db, file) = open();
    let sync = SyncService::new(&db);
    block_on(sync.turn_off()).unwrap();
    let triggers = || -> i64 {
        let sql =
            "SELECT count(*) FROM sqlite_schema WHERE type = 'trigger' AND name GLOB 'sync_*'";
        file.query_row(sql, [], |row| row.get(0)).unwrap()
    };
    assert_eq!(triggers(), 0);
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Plan", vec!["a".into(), "b".into()])).unwrap();
    block_on(pages.rename(page, "Goals")).unwrap();
    assert!(!block_on(sync.is_on()).unwrap());
    assert_eq!(all_unsent(&db), []);

    let claude = SyncService::new(&db.by("Claude Code"));
    assert!(matches!(
        block_on(claude.turn_on()),
        Err(Error::OnlyTheUser)
    ));
    block_on(sync.turn_on()).unwrap();
    assert!(block_on(sync.is_on()).unwrap());
    assert!(triggers() > 0);
    check(&db, &FullCopy::new(), &copy(&file));
    // A second turn on keeps the marks.
    agree_all(&db);
    block_on(sync.turn_on()).unwrap();
    assert_eq!(all_unsent(&db), []);

    block_on(sync.turn_off()).unwrap();
    let marks: i64 = file
        .query_row("SELECT count(*) FROM sync_row", [], |row| row.get(0))
        .unwrap();
    assert_eq!((triggers(), marks), (0, 0));
}

/// A row that goes back to its agreed version needs no send, and a new row that goes again also.
#[test]
fn a_row_back_at_its_agreed_version_needs_no_send() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Plan", vec!["a".into()])).unwrap();
    agree_all(&db);
    let before = copy(&file);
    block_on(pages.rename(page, "Goals")).unwrap();
    let (new, after) = (BlockId::new(), None);
    let block = Block::new(new, "new".into());
    block_on(pages.save_blocks(page, vec![(block, after)], vec![])).unwrap();
    block_on(pages.save_blocks(page, vec![], vec![new])).unwrap();
    block_on(pages.rename(page, "Plan")).unwrap();
    // The time of the last change is new, and sync sends only it.
    check(&db, &before, &copy(&file));
    let unsent = all_unsent(&db);
    assert_eq!(unsent.len(), 1, "{unsent:?}");
    let edited = |values: &Option<Vec<Value>>| values.as_ref().unwrap()[2].clone();
    let change = &unsent[0];
    file.execute("UPDATE page SET edited_at = ?1", [edited(&change.agreed)])
        .unwrap();
    assert_eq!(all_unsent(&db), []);
}

/// A renumber gives each block of the page a new key. Each block keeps its agreed key, and a block that the
/// save did not change sends only its key.
#[test]
fn a_renumber_keeps_the_agreed_order_keys() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let lines = (0..50).map(|index| index.to_string()).collect();
    let page = block_on(pages.add("Long", lines)).unwrap();
    agree_all(&db);
    let before = copy(&file);
    let keys = column(&file, "block", "order_key");
    let first = block_on(pages.text(page)).unwrap().blocks()[0].id();
    // Enter again and again after the first line makes each key longer, until the page gets new keys.
    let mut after = first;
    for _ in 0..40 {
        let block = Block::new(BlockId::new(), "new".into());
        let id = block.id();
        block_on(pages.save_blocks(page, vec![(block, Some(after))], vec![])).unwrap();
        after = id;
    }
    let renumbered = column(&file, "block", "order_key");
    let moved = keys
        .iter()
        .filter(|(key, value)| renumbered[*key] != **value);
    assert!(moved.count() > 40, "the page got no new keys");
    check(&db, &before, &copy(&file));
}

/// A row that changed after the read stays unsent, with the version that sync sent as its agreed version. A
/// row with no change since the read needs no send.
#[test]
fn only_a_row_with_no_change_since_the_read_is_agreed() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Plan", vec!["a".into()])).unwrap();
    let read = all_unsent(&db);
    block_on(pages.rename(page, "Goals")).unwrap();
    let sent = copy(&file);
    let rows: Vec<Row> = read.into_iter().map(|change| change.row).collect();
    block_on(db.write(move |db: &Connection| Ok(mark_agreed(db, &rows)?))).unwrap();
    let left = all_unsent(&db);
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].row.table.name, "page");
    let title = |values: &Option<Vec<Value>>| values.as_ref().unwrap()[0].clone();
    assert_eq!(title(&left[0].agreed), Value::Text("Plan".into()));
    assert_eq!(title(&left[0].row.values), Value::Text("Goals".into()));
    let key = ("page", left[0].row.key.clone());
    assert_eq!(left[0].row.values.as_ref(), sent.get(&key));
}

/// A batch stops at the limit, but has all the unsent pages, thus a page never comes in a batch before the
/// page that it is in.
#[test]
fn a_batch_has_all_the_pages_or_none() {
    let (_folder, db, _file) = open();
    let pages = PagesService::new(&db);
    let top = block_on(pages.create(None)).unwrap().id();
    for _ in 0..3 {
        block_on(pages.create(Some(top))).unwrap();
    }
    let batch = block_on(db.write(|db: &Connection| Ok(unsent(db, 2)?))).unwrap();
    let names: Vec<_> = batch.iter().map(|change| change.row.table.name).collect();
    // The person of this device, and then the four pages, with no block.
    assert_eq!(names, ["person", "page", "page", "page", "page"]);
}

/// A picture that no block or version uses goes from this device only, because another device can still
/// use it.
#[test]
fn a_removed_picture_stays_on_the_other_devices() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.create(None)).unwrap().id();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&[0, 0, 0, 2, 0, 0, 0, 3]);
    block_on(AssetsService::new(&db).add_to_page(page, png)).unwrap();
    agree_all(&db);
    let before = copy(&file);
    block_on(pages.trash(vec![page])).unwrap();
    block_on(pages.delete(page)).unwrap();
    assert_eq!(
        block_on(AssetsService::new(&db).remove_unused()).unwrap(),
        1
    );
    check(&db, &before, &copy(&file));
}

/// The triggers come back as this version of Mind has them when the file opens, also after an older
/// version or another program changed them. An open with the right triggers changes nothing.
#[test]
fn the_triggers_come_back_at_the_open() {
    let (folder, db, file) = open();
    let triggers = || -> Vec<String> {
        let sql = "SELECT sql FROM sqlite_schema WHERE type = 'trigger' AND name GLOB 'sync_*' ORDER BY name";
        let mut rows = file.prepare(sql).unwrap();
        let rows = rows.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let wanted = triggers();
    // An open of a file with the right triggers writes nothing.
    let schema = || -> i64 {
        file.query_row("PRAGMA schema_version", [], |row| row.get(0))
            .unwrap()
    };
    let old = schema();
    drop(Database::open(folder.0.join("mind.db")).unwrap());
    assert_eq!(schema(), old);
    file.execute_batch(
        "DROP TRIGGER sync_block_delete; DROP TRIGGER sync_page_update; \
         CREATE TRIGGER sync_page_update AFTER UPDATE OF title ON page BEGIN SELECT 1; END;",
    )
    .unwrap();
    drop(db);
    let db = Database::open(folder.0.join("mind.db")).unwrap();
    assert_eq!(triggers(), wanted);
    let page = block_on(PagesService::new(&db).create(None)).unwrap().id();
    agree_all(&db);
    let before = copy(&file);
    block_on(PagesService::new(&db).set_icon(page, Some("🌱"))).unwrap();
    check(&db, &before, &copy(&file));
}

/// A renumber on one device gives the blocks keys that the other device still uses. The other device takes
/// all of them, and has the same page.
#[test]
fn a_renumbered_page_comes_to_the_other_device() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let lines = (0..50).map(|index| index.to_string()).collect();
    let page = block_on(pages.add("Long", lines)).unwrap();
    agree_all(&db);
    let (_other_folder, other, other_file) = second(&file);
    let mut after = block_on(pages.text(page)).unwrap().blocks()[0].id();
    for _ in 0..40 {
        let block = Block::new(BlockId::new(), "new".into());
        let id = block.id();
        block_on(pages.save_blocks(page, vec![(block, Some(after))], vec![])).unwrap();
        after = id;
    }
    send(&db, &file, &other);
    assert_eq!(without_people(&other_file), without_people(&file));
    let left = all_unsent(&other);
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].row.table.name, "person");
}

/// Two devices add a block after the same block, which gives both blocks the same key. The block of this
/// device moves after the block that comes, and waits for the next send. No text goes.
#[test]
fn a_block_with_the_key_of_a_block_that_comes_moves() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Plan", vec!["first".into(), "last".into()])).unwrap();
    agree_all(&db);
    let (_other_folder, other, other_file) = second(&file);
    let first = block_on(pages.text(page)).unwrap().blocks()[0].id();
    let add = |db: &Database, text: &str| {
        let block = Block::new(BlockId::new(), text.into());
        let pages = PagesService::new(db);
        block_on(pages.save_blocks(page, vec![(block, Some(first))], vec![])).unwrap();
    };
    add(&db, "from here");
    add(&other, "from there");
    let keys = |file: &Connection| column(file, "block", "order_key");
    let same = keys(&file)
        .values()
        .filter(|key| keys(&other_file).values().any(|other| other == *key))
        .count();
    assert_eq!(same, 3, "the two new blocks have one key");
    send(&db, &file, &other);
    let texts: Vec<String> = block_on(PagesService::new(&other).text(page))
        .unwrap()
        .blocks()
        .iter()
        .map(|block| block.text().to_owned())
        .collect();
    assert_eq!(texts, ["first", "from here", "from there", "last"]);
    let left: Vec<_> = all_unsent(&other)
        .into_iter()
        .map(|change| change.row.table.name)
        .collect();
    assert!(left.contains(&"block"), "{left:?}");
}

/// Rows that went back to their agreed versions do not take the room of the rows after them in a batch.
#[test]
fn a_batch_is_empty_only_when_nothing_waits() {
    let (_folder, db, _file) = open();
    let pages = PagesService::new(&db);
    block_on(pages.add("Plan", vec!["a".into(), "b".into(), "c".into()])).unwrap();
    agree_all(&db);
    block_on(db.write(|db: &Connection| {
        db.execute("UPDATE block SET text = text || 'x'", [])?;
        db.execute("UPDATE block SET text = substr(text, 1, 1)", [])?;
        db.execute("UPDATE block SET text = upper(text) WHERE text <> 'b'", [])?;
        Ok(())
    }))
    .unwrap();
    // The first block changed, the second went back, and the third changed. Each comes one time.
    let batch = block_on(db.write(|db: &Connection| Ok(unsent(db, 2)?))).unwrap();
    assert_eq!(batch.len(), 2, "{batch:?}");
    assert_ne!(batch[0].row.key, batch[1].row.key);
    assert_eq!(all_unsent(&db).len(), 2);
}

/// An `INSERT OR REPLACE` with SQL of its own on a connection of Mind removes the old row, and the mark keeps
/// its agreed version.
#[test]
fn a_replace_keeps_the_agreed_version() {
    let (_folder, db, file) = open();
    let pages = PagesService::new(&db);
    let page = block_on(pages.add("Plan", vec!["a".into()])).unwrap();
    agree_all(&db);
    let before = copy(&file);
    block_on(db.write(move |db: &Connection| {
        db.execute(
            "INSERT OR REPLACE INTO page (id, title, tree_key, edited_at, created_by) \
             SELECT id, 'Goals', tree_key, edited_at, created_by FROM page WHERE id = ?1",
            [page.0],
        )?;
        Ok(())
    }))
    .unwrap();
    check(&db, &before, &copy(&file));
}
