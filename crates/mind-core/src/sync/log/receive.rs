//! What: This file is responsible for the receive. It gets the new entries of the log and takes them in
//! their order.
//! Why: each device takes the same entries in the same order, thus all of them end with the same notes. A
//! device sends only after it took all the entries, thus its entry comes after them.
//! How: it gets some entries at the same time, on threads that share the client, and opens them in their
//! order with the fingerprint of the entry before. Each entry, and the new place of the device, are one
//! transaction. An entry of another device writes its rows. An entry of this device is one whose answer got
//! lost, such as in a crash: its rows are then agreed. A row that meets an unsent change of this device
//! stops the receive, and nothing of the entry is written.

use std::{collections::HashSet, thread};

use rusqlite::{Connection, TransactionBehavior};

use super::{
    Syncer,
    entry::{self, Entry},
    place::{self, Place},
};
use crate::{
    Result,
    sync::{
        SyncError,
        remote::PARALLEL,
        rows::{self, Row, apply, mark_agreed},
    },
};

impl Syncer {
    /// Takes all the new entries, and returns the number of entries of other devices.
    pub(super) fn receive(&mut self) -> Result<usize> {
        let mut place = place::read(&self.db)?;
        let mut taken = 0;
        // Most rounds find no new entry. After a full batch, more entries likely wait.
        let mut width = 1;
        loop {
            let numbers = place.seen + 1..=place.seen + width;
            let names: Vec<String> = numbers.map(|number| self.entry(number)).collect();
            for (name, got) in names.iter().zip(self.get_all(&names)) {
                let Some(sealed) = got? else {
                    return Ok(taken);
                };
                let text = self.key.open(name, place.before, &sealed)?;
                let (entry, next) = (entry::decode(&text)?, place.after(&sealed));
                take(&mut self.db, &entry, &next)?;
                taken += usize::from(entry.device != place.device);
                place = next;
            }
            width = (width * 2).min(PARALLEL as i64);
        }
    }

    /// The objects `names`, each got on its own thread.
    fn get_all(&self, names: &[String]) -> Vec<Result<Option<Vec<u8>>, SyncError>> {
        let remote = &self.remote;
        thread::scope(|scope| {
            let threads: Vec<_> = names
                .iter()
                .map(|name| scope.spawn(move || remote.get(name)))
                .collect();
            let got = threads.into_iter().map(|thread| thread.join());
            got.map(|got| got.expect("a get does not panic")).collect()
        })
    }
}

/// Takes `entry`, and saves the place `after` it, in one transaction.
fn take(db: &mut Connection, entry: &Entry, after: &Place) -> Result<()> {
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if entry.device == after.device {
        mark_agreed(&transaction, &entry.rows)?;
    } else {
        write(&transaction, &entry.rows)?;
    }
    place::save(&transaction, after)?;
    // The references are checked at the commit. A row that comes can refer to a row that this device
    // removed and did not send yet, such as a new block of a page that went here.
    match transaction.commit() {
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY =>
        {
            Err(SyncError::Conflict.into())
        }
        result => Ok(result?),
    }
}

/// Writes `rows` of another device. It stops when a row meets an unsent change of this device.
fn write(db: &Connection, rows: &[Row]) -> Result<()> {
    // Step 4 merges these changes here.
    for row in rows {
        let change = rows::change(db, row.table, &row.key)?;
        if change.is_some_and(|change| change.row.values != row.values) {
            return Err(SyncError::Conflict.into());
        }
    }
    // A removal can also remove rows of this device that the other device never had, such as the new
    // blocks of a page that it deleted. shortcut: a page of this device that moves to the top level, because
    // the page that it was in went, is no conflict; step 4 merges a removal and an edit.
    let removes = rows.iter().any(|row| row.values.is_none());
    let before = match removes {
        true => rows::unsent_keys(db)?,
        false => HashSet::new(),
    };
    apply(db, rows)?;
    if removes {
        let after = rows::unsent_keys(db)?;
        let written: HashSet<_> = rows
            .iter()
            .map(|row| (row.table.name, row.key.as_str()))
            .collect();
        let gone = before.iter().any(|(table, key)| {
            !after.contains(&(*table, key.clone())) && !written.contains(&(*table, key.as_str()))
        });
        if gone {
            return Err(SyncError::Conflict.into());
        }
    }
    Ok(())
}
