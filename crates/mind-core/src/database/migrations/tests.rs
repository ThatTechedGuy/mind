//! What: This file is responsible for the tests of the migrations. Each test opens a file of an older
//! schema version, and reads its pages with the services of today.
//! Why: a wrong script can lose the notes of a user, and the user cannot go back to the old file.
//! How: `old_file` runs only the first scripts, as the older version of Mind did. The test adds rows
//! with SQL, and then opens the file.

use std::{
    env, fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures_executor::block_on;
use mind_editor::{BlockKind, page_links};
use rusqlite::Connection;
use uuid::Uuid;

use super::{STEPS, VERSION};
use crate::{
    AccessMode, AssistantsService, Database, DatabasesService, HistoryService, PageId, PageQuery,
    PageTree, PagesService, PeopleService, SyncService, database::add_functions,
};

/// Makes a file of the schema `version` in a new folder, as an older Mind left it. Returns
/// the folder, the path of the file, and a connection that adds the rows.
fn old_file(version: usize) -> (PathBuf, PathBuf, Connection) {
    let folder = env::temp_dir().join(format!("mind-migration-{}", Uuid::now_v7()));
    let path = folder.join("mind.db");
    fs::create_dir_all(&folder).unwrap();
    let db = Connection::open(&path).unwrap();
    add_functions(&db).unwrap();
    for script in &STEPS[..version] {
        db.execute_batch(script).unwrap();
    }
    db.pragma_update(None, "user_version", version as u32)
        .unwrap();
    (folder, path, db)
}

/// Opens a file of schema version 3, as Mind 0.3 left it: pages with no time of the last
/// change, no author, and no search index. Version 4 must fill all three.
#[test]
fn a_version_3_database_opens_with_its_pages_searchable() {
    let (folder, path, db) = old_file(3);
    let tent = Uuid::now_v7();
    db.execute(
        "INSERT INTO page (id, title) VALUES (?1, 'Trip'), (?2, 'Groceries')",
        (tent, Uuid::now_v7()),
    )
    .unwrap();
    db.execute(
        "INSERT INTO block (id, page_id, order_key, text) \
             VALUES (?1, ?2, '00000001', 'Pack the tent and two lamps')",
        (Uuid::now_v7(), tent),
    )
    .unwrap();
    drop(db);

    let db = Database::open(&path).unwrap();
    let pages = PagesService::new(&db);
    // The full-text index has the text of the old blocks.
    let found = block_on(pages.find(
        PageQuery {
            text: "lamp".into(),
            ..PageQuery::default()
        },
        None,
    ))
    .unwrap();
    let titles: Vec<&str> = found.rows.iter().map(|row| row.page().title()).collect();
    assert_eq!(titles, ["Trip"]);
    // The time of the last change is the time that the page was made. A UUIDv7 holds whole
    // milliseconds, thus the two times are equal.
    let trip = found.rows[0].page();
    assert_eq!(
        block_on(pages.stats(trip.id())).unwrap().edited(),
        trip.created()
    );
    // The person who uses this Mac made both pages.
    block_on(PeopleService::new(&db).me()).unwrap();
    let mine: i64 = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM page \
             WHERE created_by = (SELECT id FROM person WHERE me = 1)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(mine, 2);

    // An old block opens as a plain paragraph with no indent, and no values of a kind.
    let (_, document) = block_on(pages.open(PageId::from(tent))).unwrap();
    let block = &document.blocks()[0];
    assert_eq!((block.kind(), block.depth()), (BlockKind::Paragraph, 0));
    assert!(block.spans().is_empty());
    let data: Vec<u8> = Connection::open(&path)
        .unwrap()
        .query_row("SELECT data FROM block", [], |row| row.get(0))
        .unwrap();
    assert!(data.is_empty());
    // An old block has no file.
    let asset: Option<Vec<u8>> = Connection::open(&path)
        .unwrap()
        .query_row("SELECT asset FROM block", [], |row| row.get(0))
        .unwrap();
    assert_eq!(asset, None);

    drop((pages, db));
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 7, as Mind 0.3.0 left it, and reads the tree and the
/// favourites. A page comes back from the Trash to its place in both. A new page and a new
/// favourite go after all the others, also after the pages in the Trash.
#[test]
fn a_version_7_database_opens_as_a_tree_with_its_favourites_in_order() {
    let (folder, path, db) = old_file(7);
    // The ids go up from A to F, but the rows go in in another order. The favourites are in
    // the order E, D, A, B: D is in the Trash, and A and B have the same time.
    let ids: Vec<PageId> = (0..6).map(|_| PageId(Uuid::now_v7())).collect();
    let rows = [
        (4, "E", Some(10), None),
        (1, "B", Some(30), None),
        (5, "F", None, Some(50)),
        (0, "A", Some(30), None),
        (3, "D", Some(20), Some(40)),
        (2, "C", None, None),
    ];
    for (index, title, favourite, trashed) in rows {
        let id = ids[index].0;
        db.execute(
            "INSERT INTO page (id, title, favourite_at, trashed_at, edited_at, icon) \
             VALUES (?1, ?2, ?3, ?4, 5, '🚀')",
            (id, title, favourite, trashed),
        )
        .unwrap();
        for (key, text) in [("00000001", "First"), ("00000002", "Second")] {
            db.execute(
                "INSERT INTO block (id, page_id, order_key, text, kind) \
                 VALUES (?1, ?2, ?3, ?4, 1)",
                (Uuid::now_v7(), id, key, format!("{text} of {title}")),
            )
            .unwrap();
        }
    }
    drop(db);

    let pages = PagesService::new(&Database::open(&path).unwrap());
    let tree = || block_on(pages.tree()).unwrap();
    let titles = |tree: &PageTree, ids: &[PageId]| -> String {
        let title = |id: &PageId| tree.page(*id).unwrap().title().to_owned();
        ids.iter().map(title).collect()
    };
    let shown = || {
        let tree = tree();
        let top = titles(&tree, tree.children(None));
        (top, titles(&tree, tree.favourites()))
    };
    assert_eq!(shown(), ("ABCE".into(), "EAB".into()));
    assert!(tree().pages().iter().all(|page| page.icon() == Some("🚀")));
    for (id, title) in ids.iter().zip(["A", "B", "C", "D", "E", "F"]) {
        let lines = [format!("First of {title}"), format!("Second of {title}")];
        assert_eq!(block_on(pages.preview(*id, 5)).unwrap(), lines);
    }

    // F is still in the Trash, thus the key of the new page must be after its key.
    let new = block_on(pages.create(None)).unwrap().id();
    block_on(pages.rename(new, "G")).unwrap();
    block_on(pages.set_favourites(vec![new, ids[2]], true)).unwrap();
    block_on(pages.restore(vec![ids[3], ids[5]])).unwrap();
    assert_eq!(shown(), ("ABCDEFG".into(), "EDABGC".into()));

    // The file is of the newest version, and each `REFERENCES` is correct.
    let db = Connection::open(&path).unwrap();
    let version: u32 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, VERSION);
    assert!(
        !db.prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop((pages, db));
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 10, as Mind 0.4 left it. The pages keep their tree, their
/// text, and their favourites, no page is a database, and a new database works in the file.
#[test]
fn a_version_10_database_opens_with_its_tree_and_takes_a_database() {
    let (folder, path, db) = old_file(10);
    let (plans, trip) = (PageId(Uuid::now_v7()), PageId(Uuid::now_v7()));
    db.execute(
        "INSERT INTO page (id, title, parent_id, tree_key, edited_at, favourite_at, \
         favourite_key) \
         VALUES (?1, 'Plans', NULL, '00000001', 5, 6, '00000001'), \
         (?2, 'Trip', ?1, '00000001', 5, NULL, NULL)",
        (plans.0, trip.0),
    )
    .unwrap();
    db.execute(
        "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, '00000001', 'Tent')",
        (Uuid::now_v7(), trip.0),
    )
    .unwrap();
    drop(db);

    let db = Database::open(&path).unwrap();
    let pages = PagesService::new(&db);
    let tree = block_on(pages.tree()).unwrap();
    assert_eq!(tree.children(None), [plans]);
    assert_eq!(tree.children(Some(plans)), [trip]);
    assert_eq!(tree.favourites(), [plans]);
    assert!(!tree.pages().iter().any(|page| page.is_database()));
    assert_eq!(block_on(pages.preview(trip, 5)).unwrap(), ["Tent"]);
    let database = block_on(DatabasesService::new(&db).create(Some(plans))).unwrap();
    assert!(database.is_database());
    let tree = block_on(pages.tree()).unwrap();
    assert_eq!(tree.children(Some(plans)), [trip, database.id()]);
    drop((pages, db));
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 11 with a page and its text. The text is in the table of the
/// words, thus a search with a typing error finds it, and the link of a new block is in the
/// table of the links.
#[test]
fn a_version_11_database_opens_with_its_words_and_takes_links() {
    let (folder, path, db) = old_file(11);
    let (trip, plans) = (Uuid::now_v7(), Uuid::now_v7());
    db.execute(
        "INSERT INTO page (id, title, tree_key, edited_at) \
         VALUES (?1, 'Trip', '00000001', 5), (?2, 'Plans', '00000002', 6)",
        (trip, plans),
    )
    .unwrap();
    for (page, text) in [(trip, "Pack the Tent"), (plans, "")] {
        db.execute(
            "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, '00000001', ?3)",
            (Uuid::now_v7(), page, text),
        )
        .unwrap();
    }
    drop(db);

    let pages = PagesService::new(&Database::open(&path).unwrap());
    let query = PageQuery {
        text: "tnet".into(),
        ..PageQuery::default()
    };
    let found = block_on(pages.find(query, None)).unwrap().rows;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line().unwrap().text, "Pack the Tent");
    let (_, mut document) = block_on(pages.open(PageId(plans))).unwrap();
    let ops = page_links::insert(&document, 0, 0..0, trip, "Trip");
    ops.iter().for_each(|op| _ = document.apply(op));
    let ids = vec![document.blocks()[0].id()];
    block_on(pages.save_changes(PageId(plans), &document, ids)).unwrap();
    let backlinks = block_on(pages.backlinks(PageId(trip))).unwrap();
    assert_eq!(backlinks.len(), 1);
    assert_eq!(backlinks[0].title(), "Plans");
    drop(pages);
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 12 with a page and its text, and a page in the Trash. The first change
/// keeps the text from before it as a version. The pages that were in the Trash for years get 30 days
/// from now, and each step stays one row.
#[test]
fn a_version_12_database_opens_and_keeps_the_old_text_as_a_version() {
    let (folder, path, db) = old_file(12);
    let trip = PageId(Uuid::now_v7());
    let (gone, inside, early) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    db.execute(
        "INSERT INTO page (id, title, tree_key, edited_at, trashed_at, parent_id) \
         VALUES (?1, 'Trip', '00000001', 5, NULL, NULL), (?2, 'Gone', '00000002', 6, 7, NULL), \
         (?3, 'Inside', '00000001', 6, 7, ?2), (?4, 'Early', '00000002', 6, 6, ?2)",
        (trip.0, gone, inside, early),
    )
    .unwrap();
    db.execute(
        "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, '00000001', 'Tent')",
        (Uuid::now_v7(), trip.0),
    )
    .unwrap();
    drop(db);

    let db = Database::open(&path).unwrap();
    let (pages, history) = (PagesService::new(&db), HistoryService::new(&db));
    assert_eq!(block_on(history.list(trip)).unwrap().len(), 1);
    block_on(pages.rename(trip, "Holiday")).unwrap();
    let versions = block_on(history.list(trip)).unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[1].edited(), UNIX_EPOCH + Duration::from_millis(5));
    let (title, text) = block_on(history.restore(trip, versions[1].id().unwrap())).unwrap();
    assert_eq!((title.as_str(), text.blocks()[0].text()), ("Trip", "Tent"));
    assert_eq!(
        block_on(pages.delete_expired(SystemTime::now())).unwrap(),
        0
    );
    let rows: Vec<_> = block_on(pages.trashed(""))
        .unwrap()
        .iter()
        .map(|row| {
            let days = row.days_left(SystemTime::now());
            (row.page().title().to_owned(), row.step().len(), days)
        })
        .collect();
    assert_eq!(
        rows,
        [("Gone".to_owned(), 2, 30), ("Early".to_owned(), 1, 30)]
    );
    drop((pages, history, db));
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 13 with a page and its text. Assistants can write everywhere, as the
/// default is, and a change of an assistant keeps the old text for Undo.
#[test]
fn a_version_13_database_opens_and_lets_assistants_write() {
    let (folder, path, db) = old_file(13);
    let trip = PageId(Uuid::now_v7());
    db.execute(
        "INSERT INTO page (id, title, tree_key, edited_at) VALUES (?1, 'Trip', '00000001', 5)",
        [trip.0],
    )
    .unwrap();
    db.execute(
        "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, '00000001', 'Tent')",
        (Uuid::now_v7(), trip.0),
    )
    .unwrap();

    let new = Database::open(&path).unwrap();
    let access = block_on(AssistantsService::new(&new).access()).unwrap();
    assert_eq!((access.mode, access.pages), (AccessMode::Free, None));
    let pages = PagesService::new(&new.by("Claude Code"));
    assert_eq!(block_on(pages.preview(trip, 5)).unwrap(), ["Tent"]);
    block_on(pages.rename(trip, "Holiday")).unwrap();
    let kept: (String, String, String) = db
        .query_row(
            "SELECT name, before, after FROM assistant_cell",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(kept, ("title".into(), "Trip".into(), "Holiday".into()));
    drop((pages, new, db));
    let _ = fs::remove_dir_all(folder);
}

/// Opens a file of schema version 14 with a page. Sync is off and marks nothing, and turning it on marks
/// the page and its text.
#[test]
fn a_version_14_database_opens_with_sync_off() {
    let (folder, path, db) = old_file(14);
    let trip = PageId(Uuid::now_v7());
    db.execute(
        "INSERT INTO page (id, title, tree_key, edited_at) VALUES (?1, 'Trip', '00000001', 5)",
        [trip.0],
    )
    .unwrap();
    db.execute(
        "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, '00000001', 'Tent')",
        (Uuid::now_v7(), trip.0),
    )
    .unwrap();

    let new = Database::open(&path).unwrap();
    let sync = SyncService::new(&new);
    assert!(!block_on(sync.is_on()).unwrap());
    block_on(PagesService::new(&new).rename(trip, "Holiday")).unwrap();
    let marks = |kind: &str| -> i64 {
        let sql = "SELECT count(*) FROM sync_row WHERE kind = ?1 AND existed = 0";
        db.query_row(sql, [kind], |row| row.get(0)).unwrap()
    };
    assert_eq!(marks("page"), 0);
    block_on(sync.turn_on()).unwrap();
    assert_eq!((marks("page"), marks("block"), marks("person")), (1, 1, 1));
    drop((sync, new, db));
    let _ = fs::remove_dir_all(folder);
}
