//! What: This file is responsible for the tables of the database. It also changes an older database
//! to the current tables.
//! Why: a database file lives longer than one version of the app. Each version must open the
//! files of the older versions, and must not write to the files of a newer version.
//! How: SQLite keeps a number in `user_version`. `STEPS` holds one SQL script for each schema
//! version. `migrate` runs the scripts after the number in the file, in one transaction, and
//! then writes the new number.

use rusqlite::{Connection, TransactionBehavior};

use crate::{Error, Result};

/// One script for each schema version. Item 0 makes version 1. Add new versions at the end,
/// and do not change a script that a released version ran.
const STEPS: &[&str] = &[
    // Version 1: pages and their blocks.
    // `STRICT` makes SQLite refuse a value of the wrong type.
    // Ids are UUIDv7 values as 16-byte blobs.
    // `order_key` sorts the blocks of a page as text. A new block between two blocks gets a key
    // between their keys, thus an insert writes one row only. `UNIQUE` also gives the index
    // that loads the blocks of a page in order.
    "
    CREATE TABLE page (
        id    BLOB PRIMARY KEY NOT NULL,
        title TEXT NOT NULL
    ) STRICT;

    CREATE TABLE block (
        id        BLOB PRIMARY KEY NOT NULL,
        page_id   BLOB NOT NULL REFERENCES page (id) ON DELETE CASCADE,
        order_key TEXT NOT NULL,
        text      TEXT NOT NULL,
        UNIQUE (page_id, order_key)
    ) STRICT;
    ",
    // Version 2: the Trash. `trashed_at` is the time, in milliseconds since 1970, that the page
    // went to the Trash. NULL means that the page is not in the Trash.
    "
    ALTER TABLE page ADD COLUMN trashed_at INTEGER;
    ",
    // Version 3: the time of the last change, and the favourites. Both times are in
    // milliseconds since 1970.
    // `edited_at` is the time that the page was last made or changed. NULL means no change
    // since the page was made in an older version: then the time that the page was made counts.
    // `favourite_at` is the time that the page became a favourite. The favourites show in this
    // order. NULL means that the page is not a favourite.
    "
    ALTER TABLE page ADD COLUMN edited_at INTEGER;
    ALTER TABLE page ADD COLUMN favourite_at INTEGER;
    ",
    // Version 4: the author of each page, the time of the last open, and the search index.
    //
    // `person` holds the people who make pages. `me` is 1 for the one person who uses this
    // Mac, and the partial index lets only one row have it. That person starts with no name;
    // the app gives it the name of the Mac account. Its id is random, because no list sorts
    // people by age. `created_by` points to the person, thus a new name shows on each page.
    //
    // `opened_at` is the time, in milliseconds since 1970, that a tab last showed the page.
    // NULL means never.
    //
    // From this version, `edited_at` is never NULL: the pages of older versions get the time
    // that they were made, which `uuid7_ms` reads from the id. Thus the indexes below can sort
    // on it.
    //
    // The indexes give the first rows of the lists in their order, with no sort of all the
    // pages: `page_recent` for the time of the last open or change, the default order of the
    // search window.
    //
    // `block_search` is the full-text index of the text of the blocks. It keeps no copy of the
    // text: `content = 'block'` reads the text from `block` by its rowid, and the triggers keep
    // the index the same as the table. `remove_diacritics` lets "cafe" find "café", and `prefix`
    // makes a search for the start of a word fast. A VACUUM can change the rowids of `block`;
    // after one, run `INSERT INTO block_search (block_search) VALUES ('rebuild')`.
    "
    CREATE TABLE person (
        id   BLOB PRIMARY KEY NOT NULL,
        name TEXT NOT NULL,
        me   INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE UNIQUE INDEX person_me ON person (me) WHERE me = 1;
    INSERT INTO person (id, name, me) VALUES (randomblob(16), '', 1);

    ALTER TABLE page ADD COLUMN created_by BLOB REFERENCES person (id);
    ALTER TABLE page ADD COLUMN opened_at INTEGER;
    UPDATE page SET created_by = (SELECT id FROM person WHERE me = 1);
    UPDATE page SET edited_at = uuid7_ms(id) WHERE edited_at IS NULL;

    CREATE INDEX page_recent ON page (max(edited_at, coalesce(opened_at, 0)))
        WHERE trashed_at IS NULL;
    CREATE INDEX page_edited ON page (edited_at) WHERE trashed_at IS NULL;
    CREATE INDEX page_opened ON page (opened_at) WHERE trashed_at IS NULL;

    CREATE VIRTUAL TABLE block_search USING fts5 (
        text,
        content = 'block',
        content_rowid = 'rowid',
        tokenize = 'unicode61 remove_diacritics 2',
        prefix = '2 3'
    );
    INSERT INTO block_search (block_search) VALUES ('rebuild');
    CREATE TRIGGER block_search_insert AFTER INSERT ON block BEGIN
        INSERT INTO block_search (rowid, text) VALUES (new.rowid, new.text);
    END;
    CREATE TRIGGER block_search_delete AFTER DELETE ON block BEGIN
        INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', old.rowid, old.text);
    END;
    CREATE TRIGGER block_search_update AFTER UPDATE OF text ON block BEGIN
        INSERT INTO block_search (block_search, rowid, text) VALUES ('delete', old.rowid, old.text);
        INSERT INTO block_search (rowid, text) VALUES (new.rowid, new.text);
    END;
    ",
    // Version 5: the icon of each page, such as an emoji. NULL means no icon: the apps show the
    // page icon.
    "
    ALTER TABLE page ADD COLUMN icon TEXT;
    ",
    // Version 6: the kind and the depth of each block. `kind` is the code of
    // `BlockKind::code`, such as 1 for a heading 1. 0 is a paragraph, thus the blocks of older
    // versions stay paragraphs. `depth` is the level of the indent, 0 at the left edge. The
    // page stays one flat list in the order of `order_key`: the blocks after a block that are
    // deeper are its children.
    "
    ALTER TABLE block ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE block ADD COLUMN depth INTEGER NOT NULL DEFAULT 0;
    ",
    // Version 7: the styles of the text of each block, such as bold, as the bytes of
    // `pages::styles`. An empty blob is plain text, thus the blocks of older versions stay
    // plain, and a block with no styles costs no bytes.
    "
    ALTER TABLE block ADD COLUMN styles BLOB NOT NULL DEFAULT x'';
    ",
    // Version 8: the values of the kind of each block that its code does not hold, such as the
    // open state of a toggle, as the bytes of `pages::kind_data`. An empty blob is no values,
    // thus the blocks of older versions keep their kinds, and cost no bytes.
    "
    ALTER TABLE block ADD COLUMN data BLOB NOT NULL DEFAULT x'';
    ",
    // Version 9: the files of the pages, such as pictures (decision 4 of Slice 4). `asset` holds
    // each file once: `format` is the code of `AssetFormat`, and `bytes` the file. The `asset`
    // column of a block points to its file, and NULL means no file, thus the blocks of older
    // versions have none. `REFERENCES` stops a block that points to a file that is not there.
    // The partial index finds the block of a file fast, thus the removal of the files that no
    // block uses at the start reads only the blocks with a file.
    "
    CREATE TABLE asset (
        id     BLOB PRIMARY KEY NOT NULL,
        format INTEGER NOT NULL,
        bytes  BLOB NOT NULL
    ) STRICT;
    ALTER TABLE block ADD COLUMN asset BLOB REFERENCES asset (id);
    CREATE INDEX block_asset ON block (asset) WHERE asset IS NOT NULL;
    ",
    // Version 10: the tree of the pages, and the order of the favourites (decisions 1, 2, and 7 of
    // Slice 6).
    //
    // `parent_id` is the page that a page is inside. NULL is the top level. When a page is deleted
    // for good, the pages inside it go to the top level, thus no page goes with another by
    // accident.
    // `tree_key` sorts the pages of one parent as text, as `order_key` sorts the blocks of a page,
    // thus a move writes one row. The keys are not `UNIQUE`: the id sorts two pages with one key.
    // `favourite_key` sorts the favourites in the same way, and `favourite_at` stays the time that
    // the page became a favourite. NULL means that the page is not a favourite.
    //
    // The pages of older versions go to the top level, oldest first, and the favourites keep
    // their order. The pages in the Trash get keys also, thus each one comes back to its place.
    // The keys are the keys of `order_key` in `pages/rules/order_keys.rs`: 8 hexadecimal digits,
    // from 1.
    //
    // The indexes come after the keys, thus each index is built one time. `page_tree` finds the
    // last page of a parent, and `page_favourite` the last favourite, with no scan of the pages.
    "
    ALTER TABLE page ADD COLUMN parent_id BLOB REFERENCES page (id) ON DELETE SET NULL;
    ALTER TABLE page ADD COLUMN tree_key TEXT NOT NULL DEFAULT '';
    ALTER TABLE page ADD COLUMN favourite_key TEXT;
    UPDATE page SET tree_key = printf('%08x', place.number)
        FROM (SELECT id, row_number() OVER (ORDER BY id) AS number FROM page) AS place
        WHERE page.id = place.id;
    UPDATE page SET favourite_key = printf('%08x', place.number)
        FROM (SELECT id, row_number() OVER (ORDER BY favourite_at, id) AS number
              FROM page WHERE favourite_at IS NOT NULL) AS place
        WHERE page.id = place.id;
    CREATE INDEX page_tree ON page (parent_id, tree_key);
    CREATE INDEX page_favourite ON page (favourite_key) WHERE favourite_key IS NOT NULL;
    ",
    // Version 11: the databases (Slice 9). A database is a page with `is_database` 1, and its rows are
    // the pages inside it, thus the Trash, the search, and the favourites need no change for them.
    //
    // `database_field` has the fields of each database. `kind` is the code of `FieldKind`, and
    // `target_id` is the database of a field that links to pages. That database can be gone, thus it
    // is no `REFERENCES`. The title of the rows is also a field, whose values are in `page.title`.
    // `database_choice` has the choices of a field, with the code of `Colour`. `database_view` has
    // the views. Its `settings` are the JSON text of `ViewSettings`: one user action changes them
    // together. The order keys are those of the blocks and the pages.
    //
    // `field_value` has one row for each value that is not empty. `ANY` keeps the type of each
    // value: see `databases/storage/values.rs`. The key starts with the field, thus the values of a
    // field are next to each other and load fast. The index finds the values of one page.
    "
    ALTER TABLE page ADD COLUMN is_database INTEGER NOT NULL DEFAULT 0;

    CREATE TABLE database_field (
        id          BLOB PRIMARY KEY NOT NULL,
        database_id BLOB NOT NULL REFERENCES page (id) ON DELETE CASCADE,
        name        TEXT NOT NULL,
        kind        INTEGER NOT NULL,
        target_id   BLOB,
        order_key   TEXT NOT NULL
    ) STRICT;
    CREATE INDEX database_field_of ON database_field (database_id);

    CREATE TABLE database_choice (
        id        BLOB PRIMARY KEY NOT NULL,
        field_id  BLOB NOT NULL REFERENCES database_field (id) ON DELETE CASCADE,
        name      TEXT NOT NULL,
        colour    INTEGER NOT NULL,
        order_key TEXT NOT NULL
    ) STRICT;
    CREATE INDEX database_choice_of ON database_choice (field_id);

    CREATE TABLE database_view (
        id          BLOB PRIMARY KEY NOT NULL,
        database_id BLOB NOT NULL REFERENCES page (id) ON DELETE CASCADE,
        name        TEXT NOT NULL,
        layout      INTEGER NOT NULL,
        settings    TEXT NOT NULL,
        order_key   TEXT NOT NULL
    ) STRICT;
    CREATE INDEX database_view_of ON database_view (database_id);

    CREATE TABLE field_value (
        field_id BLOB NOT NULL REFERENCES database_field (id) ON DELETE CASCADE,
        page_id  BLOB NOT NULL REFERENCES page (id) ON DELETE CASCADE,
        value    ANY NOT NULL,
        PRIMARY KEY (field_id, page_id)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX field_value_page ON field_value (page_id);
    ",
    // Version 12: the links between the pages, and the words of the text (Slice 7).
    //
    // `link` has a row for each page that a block links to. The styles of the block hold the
    // links, and the triggers keep the table the same as them, whatever writes the block.
    // `page_id` has no `REFERENCES`, because a link can point to a page that is deleted. An older
    // version of Mind made no links to pages, thus the table starts empty.
    //
    // `links_title` is the title that the links to the page show, while it is not the title of the
    // page. A rename writes the title at each key and the links later, and the column keeps that work
    // for the next start when Mind stops between the two. It is NULL when the links are correct.
    //
    // `search_word` has each word of four letters or more that a block had, in small letters with
    // no accents. The search reads it to find the words that are one typing error away. Such a
    // word starts or ends as the typed word does, thus `reversed` has the letters in the opposite
    // order, and each of the two reads only a small part of the table. `shown` is the word with its
    // accents: the full-text index keeps letters such as "ø" and "ß", and finds only that.
    // shortcut: a word stays when the last block with it goes, and then finds no block; make the
    // table again from `block` if it gets much larger than the words in use.
    "
    CREATE TABLE link (
        block_id BLOB NOT NULL REFERENCES block (id) ON DELETE CASCADE,
        page_id  BLOB NOT NULL,
        PRIMARY KEY (block_id, page_id)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX link_page ON link (page_id);
    ALTER TABLE page ADD COLUMN links_title TEXT;
    CREATE INDEX page_links_title ON page (id) WHERE links_title IS NOT NULL;
    CREATE TRIGGER link_insert AFTER INSERT ON block WHEN new.styles <> x'' BEGIN
        INSERT INTO link (block_id, page_id)
            SELECT new.id, unhex(value) FROM json_each(linked_pages(new.styles));
    END;
    CREATE TRIGGER link_update AFTER UPDATE OF styles ON block
        WHEN new.styles <> old.styles BEGIN
        DELETE FROM link WHERE block_id = new.id;
        INSERT INTO link (block_id, page_id)
            SELECT new.id, unhex(value) FROM json_each(linked_pages(new.styles));
    END;

    CREATE TABLE search_word (
        word     TEXT NOT NULL,
        shown    TEXT NOT NULL,
        reversed TEXT NOT NULL,
        PRIMARY KEY (word, shown)
    ) STRICT, WITHOUT ROWID;
    INSERT INTO search_word (word, reversed, shown)
        SELECT DISTINCT words.value ->> 0, words.value ->> 1, words.value ->> 2
        FROM block, json_each(search_words(block.text)) AS words;
    CREATE INDEX search_word_reversed ON search_word (reversed);
    CREATE TRIGGER search_word_insert AFTER INSERT ON block WHEN new.text <> '' BEGIN
        INSERT OR IGNORE INTO search_word (word, reversed, shown)
            SELECT value ->> 0, value ->> 1, value ->> 2 FROM json_each(search_words(new.text));
    END;
    CREATE TRIGGER search_word_update AFTER UPDATE OF text ON block BEGIN
        INSERT OR IGNORE INTO search_word (word, reversed, shown)
            SELECT value ->> 0, value ->> 1, value ->> 2 FROM json_each(search_words(new.text));
    END;
    ",
];

/// The schema version that this build writes.
const VERSION: u32 = STEPS.len() as u32;

/// Brings the database up to `VERSION`, or refuses a database from a newer version of Mind.
pub(super) fn migrate(db: &mut Connection) -> Result<()> {
    // `Immediate` takes the write lock before the read, thus two apps that open the same new
    // file do not both run the scripts.
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let found: u32 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found > VERSION {
        return Err(Error::NewerSchema {
            found,
            known: VERSION,
        });
    }
    if found == VERSION {
        return Ok(());
    }
    for script in &STEPS[found as usize..] {
        transaction.execute_batch(script)?;
    }
    transaction.pragma_update(None, "user_version", VERSION)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use futures_executor::block_on;
    use mind_editor::{BlockKind, page_links};
    use rusqlite::Connection;
    use uuid::Uuid;

    use super::{STEPS, VERSION};
    use crate::{
        Database, DatabasesService, PageId, PageQuery, PageTree, PagesService, PeopleService,
        database::add_functions,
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
}
