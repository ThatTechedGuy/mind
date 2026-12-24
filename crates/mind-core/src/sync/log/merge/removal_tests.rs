//! What: This file is responsible for the tests of the rows of the conflict table of sync where one device
//! removes data and the other device changes it. It also tests that the merge keeps the history of a page
//! that comes back, and that typing does not make an old rename new.
//! Why: a removal must never lose an edit, and a removed row must not come back without a reason.
//! How: two devices agree on a page or a database. Each one changes it, the first one sends, the second one
//! merges and sends, and the first one takes the result.

use futures_executor::block_on;
use mind_editor::Colour;
use rusqlite::Connection;

use super::{
    tests::{
        change_time, database, delete, edit, exchange, met, set_value, texts, value, with_lines,
    },
    whole,
};
use crate::{
    Choice, ChoiceId, DatabasesService, FieldKind, Met, PageId, PagesService, Value,
    sync::{
        log::tests::{Device, Log, title, two_devices},
        rows::{Change, Row, column, unsent},
        test_server::TestServer,
    },
};

/// One device removes a line, a page, or a field, and the other one changes it. The changed line, page, or
/// field stays, or comes back whole, also with the lines that nobody changed.
#[test]
fn a_removal_keeps_the_edit_whole() {
    let server = TestServer::start();
    for case in ["line", "page there", "page here", "field"] {
        let log = Log::new(server.storage());
        let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "Milk", "Bread"]);
        let want: Vec<String> = match case {
            "line" => {
                edit(&devices[0], page, 1, None);
                edit(&devices[1], page, 1, Some("Milk and honey"));
                vec!["Tea at 4".into(), "Milk and honey".into(), "Bread".into()]
            }
            "page there" => {
                delete(&devices[0], page);
                edit(&devices[1], page, 0, Some("Tea at 5"));
                edit(&devices[1], page, 2, Some("Bread rolls"));
                vec!["Tea at 5".into(), "Milk".into(), "Bread rolls".into()]
            }
            "page here" => {
                edit(&devices[0], page, 2, Some("Bread rolls"));
                delete(&devices[1], page);
                vec!["Tea at 4".into(), "Milk".into(), "Bread rolls".into()]
            }
            _ => {
                let cell = database(&devices, &mut syncers);
                let databases = DatabasesService::new(&devices[0].db);
                let content = block_on(databases.load(cell.0)).unwrap();
                block_on(databases.save(cell.0, content.remove_field(cell.1), vec![])).unwrap();
                set_value(&devices[1], cell, "blue");
                exchange(&devices, &mut syncers);
                assert_eq!(
                    value(&devices[0], cell),
                    Some(Value::Text("blue".into())),
                    "{case}"
                );
                assert_eq!(met(&devices[1])[0].met, Met::CameBack, "{case}");
                continue;
            }
        };
        exchange(&devices, &mut syncers);
        assert_eq!(texts(&devices[0], page), want, "{case}");
        assert_eq!(title(&devices[0], page), "Trip", "{case}");
        if case != "line" {
            let met = met(&devices[1]);
            let back = met.iter().filter(|own| own.met == Met::CameBack);
            assert_eq!(
                back.filter(|own| own.table == "page").count(),
                1,
                "{case}: {met:?}"
            );
        }
    }
}

/// The number of versions of `page` in the history of `device`.
fn versions(device: &Device, page: PageId) -> i64 {
    let sql = "SELECT count(*) FROM page_version WHERE page_id = ?1";
    device
        .file
        .query_row(sql, [page.0], |row| row.get(0))
        .unwrap()
}

/// A page that the other device deleted comes back with its history on the device that merges.
#[test]
fn a_page_that_comes_back_keeps_its_history() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "Milk"]);
    delete(&devices[0], page);
    edit(&devices[1], page, 1, Some("Milk and honey"));
    let before = versions(&devices[1], page);
    assert!(before > 0);
    exchange(&devices, &mut syncers);
    assert!(versions(&devices[1], page) >= before);
}

/// Whether the page `page` is on `device`.
fn exists(device: &Device, page: PageId) -> bool {
    let sql = "SELECT count(*) FROM page WHERE id = ?1";
    device
        .file
        .query_row(sql, [page.0], |row| row.get::<_, i64>(0))
        .unwrap()
        == 1
}

/// Writes the entry `rows` of another device on `device`, as a receive does.
fn take(device: &Device, rows: Vec<Row>) {
    let times = vec![0; rows.len()];
    let write = device
        .db
        .write(move |db: &Connection| super::write(db, &rows, &times, 0));
    block_on(write).unwrap();
}

/// Deletes `page` for ever on `device`, and returns the removals that it sends, split in two entries: the
/// pages first, and the rest after them, as a send that is too large for one entry.
fn split_removal(device: &Device, page: PageId) -> [Vec<Row>; 2] {
    delete(device, page);
    let rows = unsent(&device.file, usize::MAX).unwrap().into_iter();
    let rows = rows
        .map(|change| change.row)
        .filter(|row| row.values.is_none());
    let (pages, rest) = rows.partition(|row| row.table.name == "page");
    [pages, rest]
}

/// One device deletes a page for ever, and sends the page and its lines in two entries. The other device
/// changed one line. The page comes back with each of its lines.
#[test]
fn a_split_removal_keeps_each_line_of_a_page_that_comes_back() {
    let log = Log::new(TestServer::start().storage());
    let (devices, _syncers, page) = with_lines(&log, &["Tea at 4", "Milk", "Bread"]);
    edit(&devices[1], page, 0, Some("Green tea at 4"));
    let [pages, rest] = split_removal(&devices[0], page);
    assert!(!rest.is_empty());
    take(&devices[1], pages);
    take(&devices[1], rest);
    assert_eq!(
        texts(&devices[1], page),
        ["Green tea at 4", "Milk", "Bread"]
    );
}

/// One device deletes a database for ever, and sends its pages and its fields in two entries. The other
/// device renamed the database. The database comes back with its field and the choices of the field.
#[test]
fn a_split_removal_keeps_the_choices_of_a_database_that_comes_back() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, _) = two_devices(&log);
    let databases = |at: usize| DatabasesService::new(&devices[at].db);
    let id = block_on(databases(0).create(None)).unwrap().id();
    let content = block_on(databases(0).load(id)).unwrap();
    let (field, mut changes) = content.add_field(FieldKind::Choice);
    let choice = Choice {
        id: ChoiceId::new(),
        field,
        name: "High".into(),
        colour: Colour::ALL[1],
        order_key: "80".into(),
    };
    changes.push(crate::Change::Choice(choice.id, Some(choice.clone())));
    block_on(databases(0).save(id, changes, vec![])).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    block_on(PagesService::new(&devices[1].db).rename(id, "Tasks")).unwrap();
    let [pages, rest] = split_removal(&devices[0], id);
    assert!(rest.iter().any(|row| row.table.name == "database_choice"));
    take(&devices[1], pages);
    take(&devices[1], rest);
    let content = block_on(databases(1).load(id)).unwrap();
    assert!(content.field(field).is_some());
    assert_eq!(
        content.choice(choice.id).map(|own| own.name.as_str()),
        Some("High")
    );
}

/// One device renames a field and deletes a row of the database, and the entry that removes the value of
/// the row came before. The other device removed the field. The field comes back with its new name, without
/// the value of the row that went, thus the references stay correct and the receive does not stop.
#[test]
fn a_field_comes_back_without_the_values_of_a_removed_row() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, _) = two_devices(&log);
    let (id, field, row) = database(&devices, &mut syncers);
    set_value(&devices[0], (id, field, row), "red");
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    let databases = DatabasesService::new(&devices[1].db);
    let content = block_on(databases.load(id)).unwrap();
    block_on(databases.save(id, content.remove_field(field), vec![])).unwrap();
    let key = |id: uuid::Uuid| id.simple().to_string().to_uppercase();
    let removed = unsent(&devices[1].file, usize::MAX).unwrap();
    let removed = removed.into_iter().find(|change| {
        change.row.table.name == "database_field" && change.row.key == key(field.into())
    });
    let Change {
        row: field_row,
        agreed,
        ..
    } = removed.unwrap();
    let mut renamed = agreed.unwrap();
    renamed[column(field_row.table, "name")] = rusqlite::types::Value::Text("Colour".into());
    let rows = vec![
        Row {
            table: whole::table("page"),
            key: key(row.0),
            values: None,
        },
        Row {
            values: Some(renamed),
            ..field_row
        },
    ];
    take(&devices[1], rows);
    let content = block_on(databases.load(id)).unwrap();
    assert_eq!(
        content.field(field).map(|own| own.name.as_str()),
        Some("Colour")
    );
    assert!(!exists(&devices[1], row));
}

/// One device removes a field and a row of the database. The other device gives a value to the field in
/// another row. The field comes back with the new value, and the removed row stays removed.
#[test]
fn a_removed_row_does_not_come_back_with_its_field() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, _) = two_devices(&log);
    let (id, field, gone) = database(&devices, &mut syncers);
    let databases = |at: usize| DatabasesService::new(&devices[at].db);
    let (kept, saved) = databases(0).add_row(id, "Kept", vec![]);
    block_on(saved).unwrap();
    set_value(&devices[0], (id, field, gone), "red");
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    let content = block_on(databases(0).load(id)).unwrap();
    block_on(databases(0).save(id, content.remove_field(field), vec![])).unwrap();
    delete(&devices[0], gone);
    set_value(&devices[1], (id, field, kept), "blue");
    exchange(&devices, &mut syncers);
    assert_eq!(
        value(&devices[0], (id, field, kept)),
        Some(Value::Text("blue".into()))
    );
    assert!(!exists(&devices[0], gone));
}

/// One device renames a page early, and the other device renames it later. Typing in the page after the
/// early rename does not make that rename newer: the later rename wins.
#[test]
fn typing_does_not_make_an_old_rename_new() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4"]);
    block_on(PagesService::new(&devices[1].db).rename(page, "Trip B")).unwrap();
    change_time(&devices[1], "page", &[page.0], false);
    block_on(PagesService::new(&devices[0].db).rename(page, "Trip A")).unwrap();
    assert_eq!(syncers[0].round().unwrap().sent, 1);
    edit(&devices[1], page, 0, Some("Tea at 5"));
    syncers[1].round().unwrap();
    syncers[0].round().unwrap();
    assert_eq!(title(&devices[0], page), "Trip A");
    assert_eq!(title(&devices[1], page), "Trip A");
    assert_eq!(texts(&devices[0], page), ["Tea at 5"]);
}
