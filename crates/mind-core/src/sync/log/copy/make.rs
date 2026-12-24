//! What: This file is responsible for the making of a full copy. It writes all the rows that sync, as all
//! the devices have them after the last entry that this device took, as the next copy in the storage.
//! Why: the user types while the copy goes up, and a copy of 50,000 pages takes some time. The rounds must
//! go on, and a save must not wait. A stop at any point must leave no copy that a device could use.
//! How: a thread of its own with its own connection to the file. One read transaction sees the place of the
//! device and the rows at one moment, thus the copy agrees with the entry that it ends with. With the
//! write-ahead log, the saves and the rounds go on while it reads. The rows go into parts in the order of
//! `TABLES`, and the pages in the order of `order`. `log::pool` seals and makes the parts at the same time,
//! with at most `PARALLEL` parts in memory. The head goes last. When another device made a copy with the same
//! number first, the parts stay unused in the storage, and the device learns of that copy.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use uuid::Uuid;

use super::{Head, PART, head_name, known, learn, newer, part_name};
use crate::{
    Result,
    database::connect,
    sync::{
        SyncError,
        crypto::Key,
        log::{
            entry::{self, Device},
            place,
            pool::{self, RUNNING},
        },
        order,
        remote::{PARALLEL, Remote},
        rows::{Row, agreed_rows},
        tables::TABLES,
    },
};

/// The tries of one upload, when the error passes.
const TRIES: u32 = 4;

/// A copy that a thread makes.
pub(in crate::sync::log) struct Copier(JoinHandle<Result<()>>);

impl Copier {
    /// Starts to make the next copy of the database file `file` in `folder`, when this device knows of no
    /// newer copy and `entries` entries came after the newest one. The thread stops soon after `stop` is
    /// true.
    pub(in crate::sync::log) fn start(
        file: &Path,
        remote: Arc<Remote>,
        key: Key,
        folder: String,
        entries: i64,
        stop: Arc<AtomicBool>,
    ) -> Result<Self> {
        let file = file.to_owned();
        let thread = thread::Builder::new()
            .name("mind-sync-copy".into())
            .spawn(move || make(&file, &remote, &key, &folder, entries, &stop))?;
        Ok(Self(thread))
    }

    /// Whether the thread ended.
    pub(in crate::sync::log) fn ended(&self) -> bool {
        self.0.is_finished()
    }

    /// Waits for the end of the thread, and gives its result.
    pub(in crate::sync::log) fn result(self) -> Result<()> {
        self.0.join().expect("the copy does not panic")
    }
}

/// Makes the next copy of `file` in `folder`, when it is due.
fn make(
    file: &Path,
    remote: &Remote,
    key: &Key,
    folder: &str,
    entries: i64,
    stop: &AtomicBool,
) -> Result<()> {
    let mut db = connect(file)?;
    let device = place::read(&db)?.device;
    // Another device can have made a copy since this device made or took one.
    if let Some((copy, head)) = newer(remote, key, folder, known(&db)?.copy)? {
        learn(&db, &device, copy, &head, 0)?;
    }
    let transaction = db.transaction()?;
    let (place, known) = (place::read(&transaction)?, known(&transaction)?);
    let Some(before) = place.before.filter(|_| known.due(&place, entries)) else {
        return Ok(());
    };
    if place.device != device {
        return Err(SyncError::Off.into());
    }
    let copy = known.copy + 1;
    let (name, id) = (head_name(folder, copy), *Uuid::now_v7().as_bytes());
    // Each row changed at or before this time, in the clock of the storage.
    let time = remote.now().as_millisecond();
    let work = |(part, text): (i64, Vec<u8>), _: &AtomicBool| {
        let name = part_name(&name, &id, part);
        let sealed = key.seal(&name, None, &text);
        drop(text);
        let mut tries = 1;
        loop {
            match remote.make(&name, &sealed) {
                // The name is new, thus an object that is there is the part of an earlier try.
                Ok(_) => return Ok(sealed.len() as i64),
                Err(error) if error.passes() && tries < TRIES => {
                    thread::sleep(Duration::from_millis(250 << (tries - 1)));
                    tries += 1;
                }
                Err(error) => return Err(error),
            }
        }
    };
    let (parts, size) = pool::run(work, |jobs, results| {
        let mut parts = Parts {
            text: entry::start(device),
            device,
            time,
            jobs,
            results,
            stop,
            made: 0,
            running: 0,
            size: 0,
        };
        for table in TABLES {
            if table.refers_to_itself {
                let mut rows = Vec::new();
                agreed_rows(&transaction, table, |row| -> Result<()> {
                    rows.push(row);
                    Ok(())
                })?;
                for row in order::rows(rows) {
                    parts.push(&row)?;
                }
            } else {
                agreed_rows(&transaction, table, |row| parts.push(&row))?;
            }
        }
        parts.end()
    })?;
    // The read ends before the head, thus the file keeps no old version while the head goes up.
    drop(transaction);
    if stop.load(Ordering::Relaxed) {
        return Err(SyncError::Stopped.into());
    }
    let head = Head {
        seen: place.seen,
        before,
        bytes: place.bytes,
        id,
        parts,
        size,
    };
    let sealed = key.seal(&name, None, &head.encode());
    // Another device can make the head first. This device then learns of it before its next copy.
    if remote.make(&name, &sealed)? == crate::sync::remote::Made::New {
        learn(&db, &device, copy, &head, 0)?;
    }
    Ok(())
}

/// The parts of a copy that the lead of `log::pool` makes, one row at a time.
struct Parts<'a> {
    /// The part that gets the next rows.
    text: Vec<u8>,
    device: Device,
    /// The time of the change of each row.
    time: i64,
    jobs: &'a Sender<(i64, Vec<u8>)>,
    results: &'a Receiver<Result<i64, SyncError>>,
    stop: &'a AtomicBool,
    /// The parts given to the threads, those that did not end yet, and the size of those that ended.
    made: i64,
    running: usize,
    size: i64,
}

impl Parts<'_> {
    /// Puts `row` in the part, and gives the part to a thread when it is full.
    fn push(&mut self, row: &Row) -> Result<()> {
        let end = self.text.len();
        entry::put_row(&mut self.text, row, self.time);
        if self.text.len() <= PART || end == entry::start(self.device).len() {
            return Ok(());
        }
        let mut next = entry::start(self.device);
        next.extend_from_slice(&self.text[end..]);
        self.text.truncate(end);
        let full = std::mem::replace(&mut self.text, next);
        self.give(full)
    }

    /// Gives the last part to a thread, waits for all of them, and returns the number and the size of the
    /// parts.
    fn end(mut self) -> Result<(i64, i64)> {
        let last = std::mem::take(&mut self.text);
        self.give(last)?;
        while self.running > 0 {
            self.wait()?;
        }
        Ok((self.made, self.size))
    }

    /// Gives `text` to a thread as the next part, when fewer than `PARALLEL` parts are on their way.
    fn give(&mut self, text: Vec<u8>) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(SyncError::Stopped.into());
        }
        while self.running >= PARALLEL {
            self.wait()?;
        }
        self.made += 1;
        self.running += 1;
        self.jobs.send((self.made, text)).expect(RUNNING);
        Ok(())
    }

    /// Waits for the next part that ends.
    fn wait(&mut self) -> Result<()> {
        let size = self.results.recv().expect("a thread answers each job")?;
        self.running -= 1;
        self.size += size;
        Ok(())
    }
}
