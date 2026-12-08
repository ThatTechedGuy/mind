//! What: the tables of the database, and the change of an older database to the current tables.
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
