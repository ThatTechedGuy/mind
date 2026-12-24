//! What: This file is responsible for the send. It writes the changes of this device as the next entry of
//! the log.
//! Why: the storage lets only one device make each number, thus all the devices agree on the order of the
//! changes. A device must never lose a change, and never send one twice.
//! How: one transaction reads a batch of unsent rows. The upload runs with no transaction, thus the app
//! saves while it waits. When the number is free, a second transaction makes the rows agreed and saves the
//! new place. A row that changed after the read stays unsent. When the answer gets lost, the rows stay
//! unsent, and the next receive finds the entry of this device, or no entry.

use rusqlite::TransactionBehavior;

use super::{Syncer, entry, place};
use crate::{
    Result,
    sync::{
        remote::{LARGEST, Made},
        rows::{Row, any_unsent, mark_agreed, unsent},
    },
};

/// The most rows that one read of the unsent rows gives.
const BATCH: usize = 10_000;

/// The size of an entry, in bytes, after which the next row waits for the next entry. A device that joins
/// gets several entries at the same time.
const TARGET: usize = 4 * 1024 * 1024;

impl Syncer {
    /// Sends one batch of unsent rows. It returns `None` when there is nothing to send, else whether the
    /// entry is in the log. When another device has the number, the caller receives first.
    pub(super) fn send(&mut self) -> Result<Option<bool>> {
        // A read with no write lock, because most rounds have nothing to send.
        if !any_unsent(&self.db)? {
            return Ok(None);
        }
        let place = place::read(&self.db)?;
        let transaction = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changes = unsent(&transaction, BATCH)?;
        transaction.commit()?;
        if changes.is_empty() {
            return Ok(None);
        }
        let rows: Vec<Row> = changes.into_iter().map(|change| change.row).collect();
        // The seal adds fewer than 64 bytes.
        let (text, count) = entry::encode(place.device, &rows, TARGET.min(LARGEST - 64));
        let name = self.entry(place.seen + 1);
        let sealed = self.key.seal(&name, place.before, &text);
        if self.remote.make(&name, &sealed)? == Made::WasThere {
            return Ok(Some(false));
        }
        let transaction = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        mark_agreed(&transaction, &rows[..count])?;
        place::save(&transaction, &place.after(&sealed))?;
        transaction.commit()?;
        Ok(Some(true))
    }
}
