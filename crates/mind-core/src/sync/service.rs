//! What: This file is responsible for the sync service. It checks a setup code, turns sync on and off, and
//! tells whether it is on. It gives the list of the changes that met, and forgets its items.
//! Why: only the user starts or stops sync, in Settings. An assistant must not send the notes to a
//! bucket, thus the core refuses these calls for an assistant. The check of a code must not change the
//! notes, and must not keep the database thread waiting for the network.
//! How: as in the other services, each method returns a future at once. `turn_on`, `turn_off`, and `is_on`
//! send one job to the database thread, and the triggers of `marks.rs` do the rest of the work. `check`
//! runs on a thread of its own, because it waits for the storage.

use std::{io, thread};

use futures_channel::oneshot;
use rusqlite::Connection;
use uuid::Uuid;

use super::{
    SetupCode,
    conflicts::{self, Conflict},
    marks, setup,
};
use crate::{Database, Error, Result};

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

    /// Checks that the storage of `code` is ready for sync and that the code opens its log. With `first`,
    /// for the first device, it starts the log. It changes nothing on this device.
    pub fn check(&self, code: &SetupCode, first: bool) -> impl Future<Output = Result<()>> + use<> {
        let code = code.clone();
        let (reply, answer) = oneshot::channel();
        let started = thread::Builder::new()
            .name("mind-sync-check".into())
            .spawn(move || _ = reply.send(setup::check(&code, first)));
        async move {
            started?;
            // A panic of the check thread drops the reply. It must not stop the app.
            let stopped = || Error::Io(io::Error::other("the check of the storage stopped"));
            Ok(answer.await.map_err(|_| stopped())??)
        }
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

    /// The changes that met in a merge of any device that syncs, the newest first, for the list of the sync.
    pub fn conflicts(&self) -> impl Future<Output = Result<Vec<Conflict>>> + use<> {
        self.db.call(|db: &mut Connection| Ok(conflicts::list(db)?))
    }

    /// Removes the items `ids` from the list of the changes that met, such as after the user saw them. The
    /// removal syncs, thus the items go from the other devices also.
    pub fn forget_conflicts(&self, ids: Vec<Uuid>) -> impl Future<Output = Result<()>> + use<> {
        self.db
            .write_as_user(move |db: &Connection| Ok(conflicts::forget(db, &ids)?))
    }
}
