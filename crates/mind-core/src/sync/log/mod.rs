//! What: This file is responsible for the log of the sync: a numbered list of encrypted entries in the
//! storage. It starts the log on the first device, and runs the rounds that receive and send the changes.
//! Why: each device keeps all of its notes and works offline. The devices agree on the order of the
//! changes, because the storage lets only one of them make each number. A device that joins takes all the
//! entries from the first one.
//! How: `Syncer` has its own connection to the file, thus the app does not wait for it, and sees its
//! changes as those of another program. A round first receives all the new entries, and `merge` keeps the
//! unsent changes of this device on top of them. Then the round sends the unsent rows. Each call waits for
//! the network, thus the caller runs it on a thread of its own. The objects are `<folder>/mind`, which shows
//! that the setup code opens the log, `<folder>/log/<number>` from 1, and the objects of the pictures in
//! `<folder>/pictures/`, which `pictures` sends and gets. Each entry is sealed for its name and the
//! fingerprint of the entry before it.

mod entry;
mod merge;
mod pictures;
mod place;
mod receive;
mod send;
#[cfg(test)]
mod tests;

use std::{fmt, path::Path};

use jiff::Timestamp;
use rusqlite::Connection;

use super::{
    SyncError,
    crypto::Key,
    marks,
    remote::{Remote, Storage},
};
use crate::{Result, database::connect};

/// The text of the object `<folder>/mind`.
const START: &[u8] = b"Mind sync";

/// The sync of one device with the log in the storage.
pub struct Syncer {
    db: Connection,
    remote: Remote,
    key: Key,
    /// The folder of the log in the bucket, with no `/` at its end.
    folder: String,
    /// Whether the key opens the start of the log.
    checked: bool,
}

/// The keys never go into a log.
impl fmt::Debug for Syncer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Syncer")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// What a round did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Round {
    /// The number of entries of other devices that this device took.
    pub received: usize,
    /// The number of entries that this device made.
    pub sent: usize,
}

impl Syncer {
    /// Makes the sync of the database file `file` with the log in `folder` of `storage`. It sends nothing.
    /// Sync must be on for the file.
    pub fn open(file: &Path, storage: &Storage, key: Key, folder: &str) -> Result<Self> {
        let db = connect(file)?;
        if !marks::is_on(&db)? {
            return Err(SyncError::Off.into());
        }
        Ok(Self {
            db,
            remote: Remote::new(storage)?,
            key,
            folder: folder.trim_end_matches('/').to_owned(),
            checked: false,
        })
    }

    /// Starts the log, for the first device. It checks that the storage lets only one device make an
    /// object. When the log is there, it only checks that the key opens it.
    pub fn start(&mut self) -> Result<()> {
        start(&self.remote, &self.key, &self.folder)?;
        self.checked = true;
        Ok(())
    }

    /// A number that is new after each change of another connection to the file, such as a save of the
    /// app. The call reads no table.
    pub fn outside_changes(&self) -> Result<i64> {
        Ok(self
            .db
            .pragma_query_value(None, "data_version", |row| row.get(0))?)
    }

    /// Takes all the new entries of the other devices, and then sends all the unsent changes of this device.
    /// When the storage hides an entry that another device made, it stops with `SyncError::Busy`, and a
    /// later round goes on.
    pub fn round(&mut self) -> Result<Round> {
        if !self.checked {
            self.check()?;
        }
        let mut round = Round::default();
        // Whether another device made the entry that this device tried to make.
        let mut taken = false;
        loop {
            let seen = place::read(&self.db)?.seen;
            round.received += self.receive()?;
            // The storage hides the entry that it refused. A later round tries again.
            if taken && place::read(&self.db)?.seen == seen {
                return Err(SyncError::Busy(412).into());
            }
            match self.send()? {
                None => return Ok(round),
                Some(made) => {
                    round.sent += usize::from(made);
                    taken = !made;
                }
            }
        }
    }

    /// Checks that the log is there, and that the key opens it.
    fn check(&mut self) -> Result<()> {
        check(&self.remote, &self.key, &self.folder)?;
        self.checked = true;
        Ok(())
    }

    /// The time of the storage less the time of this device, in milliseconds. The clock of a device can be
    /// wrong, thus the times of the changes go into the log in the clock of the storage.
    fn ahead(&self) -> i64 {
        self.remote.now().as_millisecond() - Timestamp::now().as_millisecond()
    }

    /// The name of the entry `number`.
    fn entry(&self, number: i64) -> String {
        entry_name(&self.folder, number)
    }
}

/// Starts the log in `folder` when it is not there, and checks that `key` opens it.
pub(in crate::sync) fn start(remote: &Remote, key: &Key, folder: &str) -> Result<(), SyncError> {
    let name = format!("{folder}/mind");
    if remote.get(&name)?.is_none() {
        remote.make_first(&name, &key.seal(&name, None, START))?;
    }
    check(remote, key, folder)
}

/// Checks that the log in `folder` is there, and that `key` opens it.
pub(in crate::sync) fn check(remote: &Remote, key: &Key, folder: &str) -> Result<(), SyncError> {
    let name = format!("{folder}/mind");
    let sealed = remote.get(&name)?.ok_or(SyncError::NotStarted)?;
    match key.open(&name, None, &sealed)? == START {
        true => Ok(()),
        false => Err(SyncError::Damaged),
    }
}

/// The name of the entry `number` of the log in `folder`.
pub(in crate::sync) fn entry_name(folder: &str, number: i64) -> String {
    format!("{folder}/log/{number}")
}
