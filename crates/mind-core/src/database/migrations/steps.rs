//! What: This file is responsible for the SQL scripts of the schema versions. Each script makes one
//! version from the version before it.
//! Why: the scripts are long, and `mod.rs` keeps only the code that runs them.
//! How: `STEPS` holds one SQL script for each schema version, in order. `migrate` in `mod.rs` runs them.

/// One script for each schema version. Item 0 makes version 1. Add new versions at the end,
/// and do not change a script that a released version ran.
pub(super) const STEPS: &[&str] = &[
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
    // Version 13: the history of each page, and the time of the Trash (Slice 8).
    //
    // `page_version` has the versions of a page. The version with no `title` is the page as it is
    // now, and a page has one at most. Its text is in `block`, thus a save copies nothing. When it ends,
    // it gets the title, and `version_block` gets a copy of the blocks. `started_at` and `edited_at` are
    // the times of its first and its last change, in milliseconds since 1970. `author` is the name of
    // the assistant that made the changes. NULL is the user. A page from an older version of Mind has
    // no version until its first change.
    //
    // `version_block` has the columns of `block`, thus a version keeps the styles, the files, and the
    // depths. Its `REFERENCES` and its index keep the file of a version, as those of `block` do. A new
    // column of `block` must also come here.
    //
    // `version_link` has the title that the links to each page showed in the version. A rename does not
    // change the old versions, thus an old link gets the new title when the version opens.
    //
    // `page_trashed` finds the pages in the Trash, and the ones that are there for too long. Before this
    // version, Mind had no Trash screen and removed no page. Thus the pages that are in the Trash get all
    // of their 30 days from now, and the user can see them first. The steps keep their order, one
    // millisecond after the other.
    "
    CREATE TABLE page_version (
        id         BLOB PRIMARY KEY NOT NULL,
        page_id    BLOB NOT NULL REFERENCES page (id) ON DELETE CASCADE,
        started_at INTEGER NOT NULL,
        edited_at  INTEGER NOT NULL,
        author     TEXT,
        title      TEXT
    ) STRICT;
    CREATE INDEX page_version_of ON page_version (page_id);
    CREATE UNIQUE INDEX page_version_now ON page_version (page_id) WHERE title IS NULL;

    CREATE TABLE version_block (
        version_id BLOB NOT NULL REFERENCES page_version (id) ON DELETE CASCADE,
        block_id   BLOB NOT NULL,
        order_key  TEXT NOT NULL,
        text       TEXT NOT NULL,
        kind       INTEGER NOT NULL,
        depth      INTEGER NOT NULL,
        styles     BLOB NOT NULL,
        data       BLOB NOT NULL,
        asset      BLOB REFERENCES asset (id),
        PRIMARY KEY (version_id, block_id)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX version_block_asset ON version_block (asset) WHERE asset IS NOT NULL;

    CREATE TABLE version_link (
        version_id BLOB NOT NULL REFERENCES page_version (id) ON DELETE CASCADE,
        page_id    BLOB NOT NULL,
        title      TEXT NOT NULL,
        PRIMARY KEY (version_id, page_id)
    ) STRICT, WITHOUT ROWID;

    CREATE INDEX page_trashed ON page (trashed_at) WHERE trashed_at IS NOT NULL;
    UPDATE page SET trashed_at = unixepoch() * 1000 + step.number
    FROM (
        SELECT id, dense_rank() OVER (ORDER BY trashed_at) AS number
        FROM page WHERE trashed_at IS NOT NULL
    ) AS step
    WHERE step.id = page.id;
    ",
    // Version 14: the assistants (Slice 10).
    //
    // `assistant_access` has one row. `mode` is the code of `AccessMode`, and 2 is "change freely".
    // `everywhere` is 1 when assistants can write in all the pages. It is not the same as an empty
    // `assistant_page`: when the last allowed page is deleted for ever, assistants can write nowhere.
    //
    // `assistant_change` has one row for each transaction of an assistant, with a text for the list, and `assistant_cell` has
    // each value that it changed, before and after, for Undo. `row` is the key of the row in
    // hexadecimal digits. `ANY` keeps the type of the value. A new row has NULL before, and a removed
    // row has NULL after. The kind `page_blocks` is no table: its `before` is a JSON list of the blocks of a page after the
    // change. The values of a page that is deleted for ever go with it. The table has row ids, because a
    // value can be large, and a large value in the tree of the key makes each step in it slow.
    //
    // `assistant_mark` has the blocks that an assistant changed and that the user did not see yet.
    //
    // `assistant_request` has the changes that wait for the user in the mode "ask". `seen` is 1 when an
    // open app shows it, thus the command knows that Mind is open. `answer` is 1 for yes, 0 for no.
    //
    // `setting` has the settings of the app, which the app itself keeps in a file. `choices` has the
    // allowed values, each on its line. `asked` is 1 when an assistant set the value and the app did not
    // apply it yet.
    "
    CREATE TABLE assistant_access (
        id         INTEGER PRIMARY KEY CHECK (id = 1),
        mode       INTEGER NOT NULL,
        everywhere INTEGER NOT NULL
    ) STRICT;
    INSERT INTO assistant_access (id, mode, everywhere) VALUES (1, 2, 1);
    CREATE TABLE assistant_page (
        page_id BLOB PRIMARY KEY NOT NULL REFERENCES page (id) ON DELETE CASCADE
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE assistant_change (
        id      BLOB PRIMARY KEY NOT NULL,
        author  TEXT NOT NULL,
        summary TEXT NOT NULL,
        made_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE assistant_cell (
        change_id BLOB NOT NULL REFERENCES assistant_change (id) ON DELETE CASCADE,
        kind      TEXT NOT NULL,
        row       TEXT NOT NULL,
        name      TEXT NOT NULL,
        page_id   BLOB REFERENCES page (id) ON DELETE CASCADE,
        before    ANY,
        after     ANY,
        PRIMARY KEY (change_id, kind, row, name)
    ) STRICT;
    CREATE INDEX assistant_cell_page ON assistant_cell (page_id);
    CREATE INDEX assistant_cell_asset ON assistant_cell (before)
        WHERE kind = 'block' AND name = 'asset';

    CREATE TABLE assistant_mark (
        block_id BLOB PRIMARY KEY NOT NULL REFERENCES block (id) ON DELETE CASCADE,
        author   TEXT NOT NULL
    ) STRICT, WITHOUT ROWID;

    CREATE TABLE assistant_request (
        id      BLOB PRIMARY KEY NOT NULL,
        author  TEXT NOT NULL,
        summary TEXT NOT NULL,
        made_at INTEGER NOT NULL,
        seen    INTEGER NOT NULL DEFAULT 0,
        answer  INTEGER
    ) STRICT;

    CREATE TABLE setting (
        name    TEXT PRIMARY KEY NOT NULL,
        value   TEXT NOT NULL,
        choices TEXT NOT NULL,
        asked   INTEGER NOT NULL DEFAULT 0
    ) STRICT, WITHOUT ROWID;
    ",
    // Version 15: the rows that sync did not send yet (Slice 11). The tables stay empty while sync is off.
    //
    // `sync_row` has one row for each row of a table that syncs and that changed since the devices last
    // agreed on it. `kind` is the name of the table, and `key` the hexadecimal digits of the key of the row.
    // `existed` is 1 when the other devices had the row, and 0 for a new row.
    //
    // `sync_cell` has the agreed value of each column that changed. The other columns still have their
    // agreed values, thus a change of one column keeps one value, and a removed row keeps all of them. The
    // triggers of `sync/marks.rs` fill both tables, whatever program writes, while sync is on.
    "
    CREATE TABLE sync_row (
        kind    TEXT NOT NULL,
        key     TEXT NOT NULL,
        existed INTEGER NOT NULL,
        PRIMARY KEY (kind, key)
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE sync_cell (
        kind  TEXT NOT NULL,
        key   TEXT NOT NULL,
        name  TEXT NOT NULL,
        value ANY,
        PRIMARY KEY (kind, key, name),
        FOREIGN KEY (kind, key) REFERENCES sync_row (kind, key) ON DELETE CASCADE
    ) STRICT, WITHOUT ROWID;
    ",
    // Version 16: the place of this device in the log of the sync (Slice 11). It has one row while sync is
    // on, and none while it is off.
    //
    // `device` is a random id, which each entry of this device has. `seen` is the number of the last entry
    // that this device took, and `fingerprint` the SHA-256 of its sealed bytes, which the next entry names.
    "
    CREATE TABLE sync_log (
        device      BLOB NOT NULL,
        seen        INTEGER NOT NULL DEFAULT 0,
        fingerprint BLOB
    ) STRICT;
    INSERT INTO sync_log (device) SELECT randomblob(16)
        WHERE EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'trigger' AND name = 'sync_page_insert');
    ",
    // Version 17: the merge of the changes that two devices made to the same data (Slice 11).
    //
    // `changed_at` of `sync_row` is the time of the last change of the row on this device, in milliseconds
    // of its clock. When two devices changed one value, the newest change wins. The rows that sync marked
    // at its start have 0.
    //
    // `sync_conflict` keeps the changes that met, for the list in the app. `reason` is the code of
    // `Met`. `page_id` is the page that the user sees, and has no `REFERENCES`, because the list tells
    // also about a page that went. `kind`, `key`, and `name` are the table, the row, and the column.
    // `other` is the value that lost, and `version_id` is the version of the other device in the page
    // history, after a merge of a text.
    "
    ALTER TABLE sync_row ADD COLUMN changed_at INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE sync_conflict (
        id         BLOB PRIMARY KEY NOT NULL,
        made_at    INTEGER NOT NULL,
        reason     INTEGER NOT NULL,
        page_id    BLOB,
        kind       TEXT NOT NULL,
        key        TEXT NOT NULL,
        name       TEXT,
        other      ANY,
        version_id BLOB
    ) STRICT;
    ",
    // Version 18: the full copies of the notes in the storage (Slice 11). A new device reads the newest copy,
    // and then only the entries after it.
    //
    // `bytes` is the size of the sealed entries up to `seen`. `copy` is the number of the newest copy that
    // this device knows, or 0. `copy_seen` is the last entry in that copy, `copy_bytes` the size of the
    // entries up to it, and `copy_size` the size of the copy. These decide when a device makes the next
    // copy. `copy_taken` is the number of parts of the copy that a new device took, thus a stop does not
    // start the copy again.
    "
    ALTER TABLE sync_log ADD COLUMN bytes INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sync_log ADD COLUMN copy INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sync_log ADD COLUMN copy_seen INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sync_log ADD COLUMN copy_bytes INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sync_log ADD COLUMN copy_size INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sync_log ADD COLUMN copy_taken INTEGER NOT NULL DEFAULT 0;
    ",
];
