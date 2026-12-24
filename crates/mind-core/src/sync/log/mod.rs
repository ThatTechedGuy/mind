//! What: This file is responsible for the log of the sync: a numbered list of encrypted entries in the
//! storage. It starts the log on the first device, and runs the rounds that receive and send the changes.
//! Why: each device keeps all of its notes and works offline. The devices agree on the order of the
//! changes, because the storage lets only one of them make each number. A device that joins reads the newest
//! full copy of the notes, and then the entries after it.
//! How: `Syncer` has its own connection to the file, thus the app does not wait for it, and sees its
//! changes as those of another program. A round first receives all the new entries, and `merge` keeps the
//! unsent changes of this device on top of them. Then the round sends the unsent rows. Each call waits for
//! the network, thus the caller runs it on a thread of its own. The objects are `<folder>/mind`, which shows
//! that the setup code opens the log, `<folder>/log/<number>` from 1, and the objects of the pictures in
//! `<folder>/pictures/`, which `pictures` sends and gets, and the full copies in `<folder>/copy/`, which
//! `copy` makes and reads. Each entry is sealed for its name and the fingerprint of the entry before it. The
//! first send of a round checks that the storage still has the last entry that the device took.

mod copy;
mod entry;
mod merge;
mod pictures;
mod place;
mod pool;
mod receive;
mod send;
#[cfg(test)]
mod tests;

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use jiff::Timestamp;
use rusqlite::Connection;

use super::{
    SetupCode, SyncError,
    crypto::{Fingerprint, Key},
    marks,
    remote::{Remote, Storage},
};
use crate::{Error, Result, database::connect};

/// The text of the object `<folder>/mind`.
const START: &[u8] = b"Mind sync";

/// The wait after a copy failed, before the next try.
const COPY_WAIT: Duration = Duration::from_secs(10 * 60);

/// The wait before a second read of an object that the storage did not give. Some storages hide a new
/// object for a short time.
const MISS_WAIT: Duration = Duration::from_secs(1);

/// The sync of one device with the log in the storage.
pub struct Syncer {
    db: Connection,
    /// The database file, for the connection of a copy.
    file: PathBuf,
    remote: Arc<Remote>,
    key: Key,
    /// The folder of the log in the bucket, with no `/` at its end.
    folder: String,
    /// Whether the key opens the start of the log.
    checked: bool,
    /// Whether this round saw that the storage has the last entry that this device took.
    verified: bool,
    /// True when the work must stop soon, such as at the end of the loop.
    stop: Arc<AtomicBool>,
    /// Whether this device made the newest entry that it knows. Only that device makes the next copy, thus
    /// two devices seldom make the same copy.
    made_last: bool,
    /// The copy that a thread makes now.
    copier: Option<JoinHandle<Result<()>>>,
    /// The time before which no copy starts, after a copy failed.
    copy_after: Option<Instant>,
    /// The entries after the newest copy that make the next copy.
    copy_entries: i64,
}

/// The keys never go into a log.
impl fmt::Debug for Syncer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Syncer")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// The copy that a thread makes stops with the `Syncer`.
impl Drop for Syncer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(copier) = self.copier.take() {
            // The round of the next `Syncer` must not meet this copy.
            let _ = copy::result(copier);
        }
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
            file: file.to_owned(),
            remote: Arc::new(Remote::new(storage)?),
            key,
            folder: folder.trim_end_matches('/').to_owned(),
            checked: false,
            verified: false,
            stop: Arc::default(),
            made_last: false,
            copier: None,
            copy_after: None,
            copy_entries: copy::ENTRIES,
        })
    }

    /// Makes the sync of the database file `file` with the log of `code`. It sends nothing. Sync must be on for
    /// the file.
    pub fn with_code(file: &Path, code: &SetupCode) -> Result<Self> {
        Self::open(file, code.storage(), code.key.clone(), &code.folder)
    }

    /// Makes the work stop soon after `stop` is true: a round then ends with `SyncError::Stopped` after the
    /// entry or the part that it takes, and a copy that a thread makes stops.
    pub(in crate::sync) fn stop_with(&mut self, stop: Arc<AtomicBool>) {
        self.stop = stop;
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
    /// later round goes on. A device that took no entry starts from the newest full copy. After a round
    /// that worked, a thread makes the next copy when it is due.
    pub fn round(&mut self) -> Result<Round> {
        self.end_copy()?;
        self.verified = false;
        if !self.checked {
            self.check()?;
            self.verify()?;
        }
        let round = self.exchange()?;
        self.start_copy()?;
        Ok(round)
    }

    /// Receives and sends until nothing is left to send.
    fn exchange(&mut self) -> Result<Round> {
        let mut round = Round::default();
        // Whether another device made the entry that this device tried to make.
        let mut taken = false;
        loop {
            let seen = place::read(&self.db)?.seen;
            let received = self.receive()?;
            self.made_last &= received == 0;
            round.received += received;
            // The storage hides the entry that it refused. A later round tries again.
            if taken && place::read(&self.db)?.seen == seen {
                return Err(SyncError::Busy(412).into());
            }
            match self.send()? {
                None => return Ok(round),
                Some(made) => {
                    round.sent += usize::from(made);
                    self.made_last |= made;
                    taken = !made;
                }
            }
        }
    }

    /// Checks that the log is there, and that the key opens it.
    fn check(&mut self) -> Result<()> {
        match check(&self.remote, &self.key, &self.folder) {
            // The log was there when this device took an entry.
            Err(SyncError::NotStarted) if place::read(&self.db)?.seen > 0 => {
                thread::sleep(MISS_WAIT);
                match check(&self.remote, &self.key, &self.folder) {
                    Err(SyncError::NotStarted) => return Err(SyncError::Lost.into()),
                    result => result?,
                }
            }
            result => result?,
        }
        self.checked = true;
        Ok(())
    }

    /// Checks that the storage has the last entry that this device took, with the same bytes. A storage that
    /// was emptied or put back to an older state does not, and a send would split the log.
    fn verify(&mut self) -> Result<()> {
        let place = place::read(&self.db)?;
        if let Some(before) = place.before {
            let name = self.entry(place.seen);
            let mut sealed = self.remote.get(&name)?;
            if sealed.is_none() {
                thread::sleep(MISS_WAIT);
                sealed = self.remote.get(&name)?;
            }
            if sealed.is_none_or(|sealed| Fingerprint::of(&sealed) != before) {
                return Err(SyncError::Lost.into());
            }
        }
        self.verified = true;
        Ok(())
    }

    /// Ends a copy whose thread ended. After an error, the next copy waits. An error of the storage does not
    /// stop the sync, because a copy only makes a join fast. An error of this device stops the round.
    fn end_copy(&mut self) -> Result<()> {
        let Some(copier) = self.copier.take_if(|copier| copier.is_finished()) else {
            return Ok(());
        };
        let Err(error) = copy::result(copier) else {
            return Ok(());
        };
        self.copy_after = Some(Instant::now() + COPY_WAIT);
        match error {
            Error::Sync(error) => {
                eprintln!("mind: a full copy of the notes failed, and waits 10 minutes: {error}");
                Ok(())
            }
            error => Err(error),
        }
    }

    /// Starts a thread that makes the next copy, when it is due and no copy runs.
    fn start_copy(&mut self) -> Result<()> {
        let waits = self.copy_after.is_some_and(|after| Instant::now() < after);
        if self.copier.is_some() || waits || !self.made_last || !self.copy_due()? {
            return Ok(());
        }
        let copier = copy::start(
            &self.file,
            self.remote.clone(),
            self.key.clone(),
            self.folder.clone(),
            self.copy_entries,
            self.stop.clone(),
        )?;
        self.copier = Some(copier);
        Ok(())
    }

    /// An error when the work must stop.
    fn stopped(&self) -> Result<()> {
        match self.stop.load(Ordering::Relaxed) {
            true => Err(SyncError::Stopped.into()),
            false => Ok(()),
        }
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
