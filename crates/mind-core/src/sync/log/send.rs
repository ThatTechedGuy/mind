//! What: This file is responsible for the send. It writes the changes of this device as the next entry of
//! the log.
//! Why: the storage lets only one device make each number, thus all the devices agree on the order of the
//! changes. A device must never lose a change, and never send one twice.
//! How: the first send of a round checks that the storage still has the last entry that this device took.
//! One transaction reads a batch of unsent rows, each with the time of its change in the clock of the
//! storage. The pictures of the entry go first, as objects of their own, and then the entry. The uploads run
//! with no transaction, thus the app saves while it waits. When the number is free, a second transaction
//! makes the rows agreed and saves the new place. A row that changed after the read stays unsent. When the
//! answer gets lost, the rows stay unsent, and the next receive finds the entry of this device, or no entry.

use rusqlite::TransactionBehavior;

use super::{Syncer, entry, pictures, place};
use crate::{
    Result,
    sync::{
        remote::{LARGEST, Made},
        rows::{Row, any_unsent, mark_agreed, unsent},
    },
};

/// The most rows that one read of the unsent rows gives. A short read keeps the write lock for a short
/// time, thus a save of the app does not wait. A row of a picture has no bytes of the picture.
const BATCH: usize = 1_000;

/// The size of an entry, in bytes, after which the next row waits for the next entry. A device that joins
/// gets several entries at the same time.
const TARGET: usize = 4 * 1024 * 1024;

// The seal adds fewer than 64 bytes. One large row, such as a long text, can still make an entry longer.
const _: () = assert!(TARGET < LARGEST - 64);

impl Syncer {
    /// Sends one batch of unsent rows. It returns `None` when there is nothing to send, else whether the
    /// entry is in the log. When another device has the number, the caller receives first.
    pub(super) fn send(&mut self) -> Result<Option<bool>> {
        // A read with no write lock, because most rounds have nothing to send.
        if !any_unsent(&self.db)? {
            return Ok(None);
        }
        if !self.verified {
            self.verify()?;
        }
        loop {
            self.stopped()?;
            let place = place::read(&self.db)?;
            let transaction = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            let changes = unsent(&transaction, BATCH)?;
            transaction.commit()?;
            if changes.is_empty() {
                return Ok(None);
            }
            let ahead = self.ahead();
            let times: Vec<i64> = changes.iter().map(|change| change.at + ahead).collect();
            let rows: Vec<Row> = changes.into_iter().map(|change| change.row).collect();
            let fit = pictures::fit(&self.db, &rows)?;
            let (text, count) = entry::encode(place.device, &rows[..fit], &times, TARGET);
            let sent = &rows[..count];
            let new: Vec<String> = sent
                .iter()
                .filter(|row| row.table.name == "asset" && row.values.is_some())
                .map(|row| row.key.clone())
                .collect();
            // A picture that went since the read needs no send, and the next read leaves its row out.
            if !self.send_pictures(&new)? {
                continue;
            }
            let name = self.entry(place.seen + 1);
            let sealed = self.key.seal(&name, place.before, &text);
            if self.remote.make(&name, &sealed)? == Made::WasThere {
                return Ok(Some(false));
            }
            let transaction = self
                .db
                .transaction_with_behavior(TransactionBehavior::Immediate)?;
            mark_agreed(&transaction, sent)?;
            place::save(&transaction, &place.after(&sealed))?;
            transaction.commit()?;
            return Ok(Some(true));
        }
    }
}
