//! What: This file is responsible for the receive. It gets the new entries of the log and takes them in
//! their order.
//! Why: each device takes the same entries in the same order, thus all of them end with the same notes. A
//! device sends only after it took all the entries, thus its entry comes after them.
//! How: it gets some entries at the same time, on threads that share the client, and opens them in their
//! order with the fingerprint of the entry before. Each entry, and the new place of the device, are one
//! transaction. An entry of another device writes its rows. An entry of this device is one whose answer got
//! lost, such as in a crash: its rows are then agreed. `merge` keeps the unsent changes of this device on top
//! of the rows of another device.

use std::thread;

use rusqlite::{Connection, TransactionBehavior};

use super::{
    Syncer,
    entry::{self, Entry},
    merge,
    place::{self, Place},
};
use crate::{
    Result,
    sync::{SyncError, remote::PARALLEL, rows::mark_agreed},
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
                let ahead = self.ahead();
                take(&mut self.db, &entry, &next, ahead)?;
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

/// Takes `entry`, and saves the place `after` it, in one transaction. `ahead` is the time of the storage
/// less the time of this device, in milliseconds.
fn take(db: &mut Connection, entry: &Entry, after: &Place, ahead: i64) -> Result<()> {
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if entry.device == after.device {
        mark_agreed(&transaction, &entry.rows)?;
    } else {
        merge::write(&transaction, &entry.rows, &entry.times, ahead)?;
    }
    place::save(&transaction, after)?;
    // The references are checked at the commit. The merge brings back each row that a row refers to, thus
    // this is a fault of the merge, and the receive stops with nothing written.
    match transaction.commit() {
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY =>
        {
            Err(SyncError::Conflict.into())
        }
        result => Ok(result?),
    }
}
