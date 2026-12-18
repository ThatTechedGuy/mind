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
    use std::{env, fs};

    use futures_executor::block_on;
    use mind_editor::BlockKind;
    use rusqlite::Connection;
    use uuid::Uuid;

    use super::STEPS;
    use crate::{Database, PageId, PageQuery, PagesService, PeopleService};

    /// Opens a file of schema version 3, as Mind 0.3 left it: pages with no time of the last
    /// change, no author, and no search index. Version 4 must fill all three.
    #[test]
    fn a_version_3_database_opens_with_its_pages_searchable() {
        let folder = env::temp_dir().join(format!("mind-migration-{}", Uuid::now_v7()));
        let path = folder.join("mind.db");
        fs::create_dir_all(&folder).unwrap();
        let tent = Uuid::now_v7();
        {
            let db = Connection::open(&path).unwrap();
            for script in &STEPS[..3] {
                db.execute_batch(script).unwrap();
            }
            db.pragma_update(None, "user_version", 3).unwrap();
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
        }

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
        // The time of the last change is the time that the page was made. A UUIDv7 holds whole milliseconds, thus the two times are equal.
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
}
