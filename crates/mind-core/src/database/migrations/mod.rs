//! What: This file is responsible for the tables of the database. It also changes an older database
//! to the current tables.
//! Why: a database file lives longer than one version of the app. Each version must open the
//! files of the older versions, and must not write to the files of a newer version.
//! How: SQLite keeps a number in `user_version`. `STEPS` in `steps.rs` holds one SQL script for each schema
//! version. `migrate` runs the scripts after the number in the file, in one transaction, and
//! then writes the new number.

mod steps;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, TransactionBehavior};

use self::steps::STEPS;
use crate::{Error, Result};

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
