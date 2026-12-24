//! What: This file is responsible for the sync service. It turns sync on and off, and tells whether it
//! is on.
//! Why: only the user starts or stops sync, in Settings. An assistant must not send the notes to a
//! bucket, thus the core refuses these calls for an assistant.
//! How: as in the other services, each method sends one job to the database thread and returns a future
//! at once. The triggers of `marks.rs` do the rest of the work.

use rusqlite::Connection;

use super::marks;
use crate::{Database, Result};

/// The sync API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct SyncService {
    db: Database,
}

impl SyncService {
    /// Makes the sync service of `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Whether sync is on.
    pub fn is_on(&self) -> impl Future<Output = Result<bool>> + use<> {
        self.db.call(|db: &mut Connection| Ok(marks::is_on(db)?))
    }

    /// Turns sync on. All the pages, databases, pictures, and favourites that are there wait for the
    /// first send.
    pub fn turn_on(&self) -> impl Future<Output = Result<()>> + use<> {
        self.db
            .write_as_user(|db: &Connection| Ok(marks::turn_on(db)?))
    }

    /// Turns sync off, and forgets which changes it did not send. A save then costs nothing for sync.
    pub fn turn_off(&self) -> impl Future<Output = Result<()>> + use<> {
        self.db
            .write_as_user(|db: &Connection| Ok(marks::turn_off(db)?))
    }
}
