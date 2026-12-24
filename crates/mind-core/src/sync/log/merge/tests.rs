//! What: This file is responsible for the tests of each row of the conflict table of sync: two devices change
//! the same data offline, and both end with the result that the table gives.
//! Why: the user must never lose the work of a device, and must be able to see what met.
//! How: two devices agree on a page. Each one changes it, the first one sends, the second one merges and
//! sends, and the first one takes the result. The second device keeps the list of what met.

use futures_executor::block_on;
use mind_editor::{Block, BlockId, BlockKind, Table};
use rusqlite::Connection;
use uuid::Uuid;

use crate::{
    DatabasesService, Error, FieldKind, HistoryService, Met, OTHER_DEVICE, PageId, PagePlace,
    PagesService, SyncService, Value,
    sync::{
        Conflict,
        log::{
            Syncer,
            tests::{Device, Log, same, title, two_devices},
        },
        test_server::TestServer,
        tests::{all_unsent, copy},
    },
};

/// The first device sends, the second one merges and sends, and the first one takes the result. Both end
/// with the same notes.
#[track_caller]
pub(super) fn exchange(devices: &[Device; 2], syncers: &mut [Syncer; 2]) {
    assert_eq!(syncers[0].round().unwrap().sent, 1);
    syncers[1].round().unwrap();
    syncers[0].round().unwrap();
    assert_eq!(all_unsent(&devices[0].db), []);
    assert_eq!(all_unsent(&devices[1].db), []);
    same(&devices[0], &devices[1]);
}

/// The changes that met on `device`.
pub(super) fn met(device: &Device) -> Vec<Conflict> {
    block_on(SyncService::new(&device.db).conflicts()).unwrap()
}

/// The texts of the blocks of `page` on `device`.
pub(super) fn texts(device: &Device, page: PageId) -> Vec<String> {
    let text = block_on(PagesService::new(&device.db).text(page)).unwrap();
    text.blocks()
        .iter()
        .map(|block| block.text().to_owned())
        .collect()
}

/// Gives the block `at` of `page` on `device` the text `text`, or removes it with `None`.
pub(super) fn edit(device: &Device, page: PageId, at: usize, text: Option<&str>) {
    let pages = PagesService::new(&device.db);
    let blocks = block_on(pages.text(page)).unwrap().blocks().to_vec();
    let block = &blocks[at];
    let before = at.checked_sub(1).map(|before| blocks[before].id());
    let (changed, removed) = match text {
        Some(text) => {
            let new = Block::new(block.id(), text.into()).with_kind(block.kind(), block.depth());
            (vec![(new, before)], vec![])
        }
        None => (vec![], vec![block.id()]),
    };
    block_on(pages.save_blocks(page, changed, removed)).unwrap();
}

/// Two devices that agree on a page with the lines `lines`.
pub(super) fn with_lines(log: &Log, lines: &[&str]) -> ([Device; 2], [Syncer; 2], PageId) {
    let (devices, mut syncers, page) = two_devices(log);
    let pages = PagesService::new(&devices[0].db);
    let text = block_on(pages.text(page)).unwrap();
    let mut before = None;
    let blocks = lines.iter().enumerate().map(|(at, line)| {
        let id = text.blocks().get(at).map_or_else(BlockId::new, Block::id);
        (Block::new(id, (*line).into()), before.replace(id))
    });
    block_on(pages.save_blocks(page, blocks.collect(), vec![])).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    (devices, syncers, page)
}

/// Different lines, different places in one line, and different cells all stay. Both whole versions are
/// in the history of the device that merges. The same words in one line give both versions in the line,
/// and a mark.
#[test]
fn changes_of_other_lines_and_words_stay_and_the_same_words_get_a_mark() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "Milk", "the cat sat"]);
    edit(&devices[0], page, 0, Some("Green tea at 4"));
    edit(&devices[0], page, 1, Some("Milk and honey"));
    edit(&devices[1], page, 0, Some("Tea at 4 pm"));
    exchange(&devices, &mut syncers);
    let want = ["Green tea at 4 pm", "Milk and honey", "the cat sat"];
    assert_eq!(texts(&devices[0], page), want);
    assert!(met(&devices[1]).is_empty());
    let history = HistoryService::new(&devices[1].db);
    let versions = block_on(history.list(page)).unwrap();
    let version = |author: Option<&str>| {
        let version = versions
            .iter()
            .find(|own| own.id().is_some() && own.author() == author);
        let (_, text) = block_on(history.open(page, version.unwrap().id())).unwrap();
        let blocks = text.blocks().iter().map(|block| block.text().to_owned());
        blocks.collect::<Vec<_>>()
    };
    assert_eq!(
        version(Some(OTHER_DEVICE)),
        ["Green tea at 4", "Milk and honey", "the cat sat"]
    );
    assert_eq!(version(None), ["Tea at 4 pm", "Milk", "the cat sat"]);

    edit(&devices[0], page, 2, Some("the cart sat"));
    edit(&devices[1], page, 2, Some("the cast sat"));
    exchange(&devices, &mut syncers);
    let line = &texts(&devices[0], page)[2];
    assert!(line.contains("cart") && line.contains("cast"), "{line}");
    let met = met(&devices[1]);
    assert_eq!(met.len(), 1, "{met:?}");
    let block = block_on(PagesService::new(&devices[1].db).text(page))
        .unwrap()
        .blocks()[2]
        .id();
    assert_eq!(
        (met[0].met, met[0].page, met[0].block),
        (Met::Merged, Some(page), Some(block))
    );
    let (title, other) =
        block_on(HistoryService::new(&devices[1].db).open(page, met[0].version)).unwrap();
    assert_eq!(
        (title.as_str(), other.blocks()[2].text()),
        ("Trip", "the cart sat")
    );
}

/// A table with two rows of two cells, in a page of its own.
fn table_page(device: &Device) -> PageId {
    let cell = |text: &str| Block::new(BlockId::new(), text.into()).with_kind(BlockKind::CELL, 2);
    let row = || Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, 1);
    let table =
        Block::new(BlockId::new(), String::new()).with_kind(BlockKind::Table(Table::NEW), 0);
    let blocks = [
        table,
        row(),
        cell("a"),
        cell("b"),
        row(),
        cell("c"),
        cell("d"),
    ];
    let pages = PagesService::new(&device.db);
    let page = block_on(pages.add("Prices", vec![])).unwrap();
    let old = block_on(pages.text(page)).unwrap().blocks()[0].id();
    let mut before = None;
    let changed = blocks
        .iter()
        .map(|block| (block.clone(), before.replace(block.id())));
    block_on(pages.save_blocks(page, changed.collect(), vec![old])).unwrap();
    page
}

/// The texts of the cells and the number of tables of `page` on `device`.
fn cells(device: &Device, page: PageId) -> (Vec<String>, usize) {
    let text = block_on(PagesService::new(&device.db).text(page)).unwrap();
    let blocks = text.blocks().iter();
    let cells = blocks.clone().filter(|block| block.kind().is_cell());
    let tables = blocks
        .filter(|block| block.kind().table().is_some())
        .count();
    (cells.map(|block| block.text().to_owned()).collect(), tables)
}

/// Different cells of a table both stay. A new row on one device and a new column on the other give two
/// tables, as in slice 10, with an item for the page. A line that both change has an item of its own.
#[test]
fn other_cells_stay_and_new_rows_and_columns_give_two_tables() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, _) = two_devices(&log);
    let page = table_page(&devices[0]);
    let pages = |at: usize| PagesService::new(&devices[at].db);
    let last = block_on(pages(0).text(page)).unwrap().blocks()[6].id();
    let note = Block::new(BlockId::new(), "the cat sat".into());
    block_on(pages(0).save_blocks(page, vec![(note, Some(last))], vec![])).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    edit(&devices[0], page, 2, Some("a1"));
    edit(&devices[1], page, 6, Some("d2"));
    exchange(&devices, &mut syncers);
    assert_eq!(
        cells(&devices[0], page),
        (vec!["a1".into(), "b".into(), "c".into(), "d2".into()], 1)
    );

    let text = block_on(pages(0).text(page)).unwrap();
    let row = Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, 1);
    let new = |text: &str| Block::new(BlockId::new(), text.into()).with_kind(BlockKind::CELL, 2);
    let (one, two) = (new("e"), new("f"));
    let last = text.blocks()[6].id();
    let rows = vec![
        (row.clone(), Some(last)),
        (one.clone(), Some(row.id())),
        (two, Some(one.id())),
    ];
    block_on(pages(0).save_blocks(page, rows, vec![])).unwrap();
    let text = block_on(pages(1).text(page)).unwrap();
    let column =
        [(3, "x"), (6, "y")].map(|(after, name)| (new(name), Some(text.blocks()[after].id())));
    block_on(pages(1).save_blocks(page, column.to_vec(), vec![])).unwrap();
    // Both devices also change the same words of the line under the table, thus the page has two items.
    let line = |at: usize| {
        let text = block_on(pages(at).text(page)).unwrap();
        text.blocks()
            .iter()
            .position(|block| block.text() == "the cat sat")
            .unwrap()
    };
    edit(&devices[0], page, line(0), Some("the cart sat"));
    edit(&devices[1], page, line(1), Some("the cast sat"));
    exchange(&devices, &mut syncers);
    let (cells, tables) = cells(&devices[0], page);
    assert_eq!(tables, 2, "{cells:?}");
    for cell in ["a1", "b", "c", "d2", "e", "f", "x", "y"] {
        assert!(cells.contains(&cell.to_owned()), "{cell} in {cells:?}");
    }
    let met = met(&devices[1]);
    assert!(met.iter().all(|item| item.met == Met::Merged), "{met:?}");
    let mut tables: Vec<&str> = met.iter().map(|item| item.table.as_str()).collect();
    tables.sort();
    assert_eq!(tables, ["block", "page"]);
}

/// Moves the time of the unsent change of the row `ids` of `table` on `device`: later or earlier than the
/// change of the other device.
pub(super) fn change_time(device: &Device, table: &str, ids: &[Uuid], later: bool) {
    let sql = "UPDATE sync_row SET changed_at = changed_at + ?3 WHERE kind = ?1 AND key = ?2";
    let key: String = ids
        .iter()
        .map(|id| id.simple().to_string().to_uppercase())
        .collect();
    let shift: i64 = if later { 60_000 } else { -3_600_000 };
    assert_eq!(device.file.execute(sql, (table, key, shift)).unwrap(), 1);
}

/// Both devices give the page a title and an icon. The newest change wins, also when it reaches the storage
/// last, and the list has the value that lost. A change of one value on one device stays.
#[test]
fn the_newest_change_of_a_value_wins() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = two_devices(&log);
    for (second_is_newer, want, lost) in [(true, "Trip B", "Trip A"), (false, "Trip A", "Trip B")] {
        let pages = |at: usize| PagesService::new(&devices[at].db);
        block_on(pages(0).rename(page, "Trip A")).unwrap();
        block_on(pages(1).rename(page, "Trip B")).unwrap();
        block_on(pages(1).set_icon(page, Some(if second_is_newer { "🌱" } else { "🌊" }))).unwrap();
        change_time(&devices[1], "page", &[page.0], second_is_newer);
        exchange(&devices, &mut syncers);
        assert_eq!(title(&devices[0], page), want);
        let met = met(&devices[1]);
        let last = &met[0];
        assert_eq!(
            (
                last.met,
                last.page,
                last.column.as_deref(),
                last.other.as_deref()
            ),
            (Met::Newest, Some(page), Some("title"), Some(lost))
        );
        block_on(SyncService::new(&devices[1].db).forget_conflicts(vec![last.id])).unwrap();
        block_on(pages(0).rename(page, "Trip")).unwrap();
        syncers[0].round().unwrap();
        syncers[1].round().unwrap();
    }
    let icon: Option<String> = devices[0]
        .file
        .query_row("SELECT icon FROM page WHERE id = ?1", [page.0], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(icon.as_deref(), Some("🌊"));
}

/// A database with one text field and one row, on the first device of two that agree on it.
pub(super) fn database(
    devices: &[Device; 2],
    syncers: &mut [Syncer; 2],
) -> (PageId, crate::FieldId, PageId) {
    let databases = DatabasesService::new(&devices[0].db);
    let id = block_on(databases.create(None)).unwrap().id();
    let content = block_on(databases.load(id)).unwrap();
    let (field, changes) = content.add_field(FieldKind::Text);
    block_on(databases.save(id, changes, vec![])).unwrap();
    let (row, saved) = databases.add_row(id, "Row", vec![]);
    block_on(saved).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    syncers[0].round().unwrap();
    (id, field, row)
}

/// Sets the value of `field` of `row` in the database `id` on `device`.
pub(super) fn set_value(
    device: &Device,
    (id, field, row): (PageId, crate::FieldId, PageId),
    text: &str,
) {
    let change = crate::Change::Value(row, field, Some(Value::Text(text.into())));
    block_on(DatabasesService::new(&device.db).save(id, vec![change], vec![])).unwrap();
}

/// The value of `field` of `row` in the database `id` on `device`.
pub(super) fn value(
    device: &Device,
    (id, field, row): (PageId, crate::FieldId, PageId),
) -> Option<Value> {
    let content = block_on(DatabasesService::new(&device.db).load(id)).unwrap();
    content.value(row, field).cloned()
}

/// Both devices give one cell of a database a value: the newest wins.
#[test]
fn the_newest_value_of_a_database_wins() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, _) = two_devices(&log);
    let cell = database(&devices, &mut syncers);
    for (second_is_newer, want) in [(false, "red 1"), (true, "blue 2")] {
        let turn = if second_is_newer { 2 } else { 1 };
        set_value(&devices[0], cell, &format!("red {turn}"));
        set_value(&devices[1], cell, &format!("blue {turn}"));
        let key = [Uuid::from(cell.1), cell.2.0];
        change_time(&devices[1], "field_value", &key, second_is_newer);
        exchange(&devices, &mut syncers);
        assert_eq!(value(&devices[0], cell), Some(Value::Text(want.into())));
        let met = met(&devices[1]);
        let note = (met[0].met, met[0].table.as_str(), met[0].page);
        assert_eq!(note, (Met::Newest, "field_value", Some(cell.2)));
    }
}

/// Moves a page to the Trash, and deletes it for ever.
pub(super) fn delete(device: &Device, page: PageId) {
    let pages = PagesService::new(&device.db);
    block_on(pages.trash(vec![page])).unwrap();
    block_on(pages.delete(page)).unwrap();
}

/// Whether `page` is in the Trash on `device`.
fn is_trashed(device: &Device, page: PageId) -> bool {
    let sql = "SELECT trashed_at IS NOT NULL FROM page WHERE id = ?1";
    device
        .file
        .query_row(sql, [page.0], |row| row.get(0))
        .unwrap()
}

/// One device moves a page to the Trash, and the other one changes its text. The page stays in the Trash
/// with the new text, and the list tells it, on each side.
#[test]
fn a_page_in_the_trash_keeps_the_new_text() {
    let server = TestServer::start();
    for trash_first in [true, false] {
        let log = Log::new(server.storage());
        let (devices, mut syncers, page) = two_devices(&log);
        let (trashing, editing) = if trash_first { (0, 1) } else { (1, 0) };
        block_on(PagesService::new(&devices[trashing].db).trash(vec![page])).unwrap();
        edit(&devices[editing], page, 0, Some("Tea at 5"));
        exchange(&devices, &mut syncers);
        assert!(is_trashed(&devices[0], page));
        assert_eq!(texts(&devices[0], page), ["Tea at 5"]);
        let met = met(&devices[1]);
        assert_eq!(
            (met[0].met, met[0].page),
            (Met::Trashed, Some(page)),
            "{trash_first}"
        );
    }
}

/// The parent of `page` on `device`.
fn parent(device: &Device, page: PageId) -> Option<PageId> {
    let sql = "SELECT parent_id FROM page WHERE id = ?1";
    let parent: Option<Uuid> = device
        .file
        .query_row(sql, [page.0], |row| row.get(0))
        .unwrap();
    parent.map(PageId)
}

/// Each device moves a page into the page that the other device moves. The move that reaches the storage
/// first stays, and the other page goes back to its old place. A new page of a page that the other device
/// deleted goes to the top level. The list tells both.
#[test]
fn moves_that_make_a_loop_go_back_and_a_page_whose_parent_went_moves_out() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, trip) = two_devices(&log);
    let plan = block_on(PagesService::new(&devices[0].db).add("Plan", vec![])).unwrap();
    syncers[0].round().unwrap();
    syncers[1].round().unwrap();
    let move_into = |at: usize, page: PageId, parent: PageId| {
        let place = PagePlace {
            id: page,
            parent: Some(parent),
            tree_key: "00000001".into(),
        };
        block_on(PagesService::new(&devices[at].db).set_places(vec![place])).unwrap();
    };
    move_into(0, trip, plan);
    move_into(1, plan, trip);
    exchange(&devices, &mut syncers);
    assert_eq!(
        (parent(&devices[0], trip), parent(&devices[0], plan)),
        (Some(plan), None)
    );
    let last = met(&devices[1]);
    assert_eq!((last[0].met, last[0].page), (Met::MovedBack, Some(plan)));

    delete(&devices[0], plan);
    let inside = block_on(PagesService::new(&devices[1].db).create(Some(trip)))
        .unwrap()
        .id();
    exchange(&devices, &mut syncers);
    assert_eq!(parent(&devices[0], inside), None);
    let last = met(&devices[1]);
    assert!(
        last.iter()
            .any(|own| (own.met, own.page) == (Met::MovedOut, Some(inside))),
        "{last:?}"
    );
}

/// A full disk at the end of a merge writes nothing of the entry, and the next round merges it again. No
/// change is lost, and none comes two times.
#[test]
fn a_stop_in_a_merge_loses_nothing() {
    let log = Log::new(TestServer::start().storage());
    let (devices, mut syncers, page) = with_lines(&log, &["Tea at 4", "Milk"]);
    edit(&devices[0], page, 0, Some("Green tea at 4"));
    edit(&devices[1], page, 1, Some("Milk and honey"));
    block_on(PagesService::new(&devices[1].db).rename(page, "Trip B")).unwrap();
    syncers[0].round().unwrap();
    let full_disk = |file: &Connection, on: bool| {
        let sql = match on {
            true => {
                "CREATE TRIGGER full_disk BEFORE INSERT ON page_version \
                     BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END"
            }
            false => "DROP TRIGGER full_disk",
        };
        file.execute_batch(sql).unwrap();
    };
    let before = copy(&devices[1].file);
    let unsent = all_unsent(&devices[1].db);
    full_disk(&devices[1].file, true);
    assert!(matches!(syncers[1].round(), Err(Error::Database(_))));
    full_disk(&devices[1].file, false);
    assert_eq!(copy(&devices[1].file), before);
    assert_eq!(all_unsent(&devices[1].db), unsent);
    syncers[1] = log.syncer(&devices[1]);
    assert_eq!(syncers[1].round().unwrap().sent, 1);
    syncers[0].round().unwrap();
    same(&devices[0], &devices[1]);
    assert_eq!(
        texts(&devices[0], page),
        ["Green tea at 4", "Milk and honey"]
    );
    assert_eq!(title(&devices[0], page), "Trip B");
}
