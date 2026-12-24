//! What: This file is responsible for the receive of pictures. It gets each picture that this device does
//! not have from the storage, and keeps it in the file.
//! Why: a device must not show a block whose picture it cannot get. The receive thus keeps the pictures of an
//! entry before it takes the entry. A picture that this device removed comes back in the same way when a
//! block of another device uses it.
//! How: the thread that leads gives one job for each object to `pool`, and a thread gets and opens it. The
//! lead gets the first object of each picture when it has room for a picture of `PART` bytes. That object
//! has the whole picture, or the size of a larger one. A larger one waits for room for all its bytes, and
//! then its parts come at the same time. A get that fails in a way that passes tries again after a wait,
//! until the round fails. Each picture goes into the file in its own short transaction, as a row that the
//! devices agree on. Thus the app saves while the rest comes, and a stop loses only the pictures that did
//! not come yet.

use std::{
    collections::VecDeque,
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use rusqlite::{Connection, TransactionBehavior, types::Value};

use super::{Head, MEMORY, PART, facts};
use crate::{
    Result,
    sync::{
        SyncError,
        log::{
            Syncer,
            pool::{self, RUNNING},
        },
        rows::{Row, mark_agreed},
        tables::TABLES,
    },
};

/// One object to get: the place of its picture in the list, and the part, or 0 for the first object. A
/// part goes into its bytes of the picture.
struct Job {
    name: String,
    picture: usize,
    part: usize,
    into: Option<(Bytes, Range<usize>)>,
}

/// The tries of one get, when the error passes.
const TRIES: usize = 4;

/// The bytes of a large picture, which the threads fill.
type Bytes = Arc<Mutex<Vec<u8>>>;

/// A large picture that waits for its parts.
struct Getting {
    head: Head,
    bytes: Bytes,
    left: usize,
}

impl Syncer {
    /// Gets each picture of `keys` that this device does not have, and keeps it in the file. A picture that
    /// the storage does not have is an error, and the device takes no entry that needs it.
    pub(in crate::sync::log) fn get_pictures(&mut self, mut keys: Vec<String>) -> Result<()> {
        keys.sort_unstable();
        keys.dedup();
        let mut missing = Vec::new();
        for key in keys {
            if facts(&self.db, &key)?.is_none() {
                missing.push(key);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = missing.iter().map(|key| self.picture(key)).collect();
        let (remote, key, db, stop) = (&self.remote, &self.key, &mut self.db, &self.stop);
        // A part goes into the picture at once, thus the parts that wait for the lead take no memory. A get that
        // can pass tries again, thus a cut line does not lose the parts that came.
        let get = |name: &str, stopped: &AtomicBool| {
            let mut tries = 1;
            loop {
                match remote.get(name) {
                    Err(error)
                        if error.passes() && tries < TRIES && !stopped.load(Ordering::Relaxed) =>
                    {
                        // A storage that is busy asks for fewer requests, and a cut line needs some time.
                        thread::sleep(Duration::from_millis(250 << (tries - 1)));
                        tries += 1;
                    }
                    got => return got,
                }
            }
        };
        let work = |job: Job, stopped: &AtomicBool| {
            let got = get(&job.name, stopped).and_then(|got| {
                let text = key.open_owned(&job.name, None, got.ok_or(SyncError::Damaged)?)?;
                let Some((bytes, range)) = job.into else {
                    return Ok(text);
                };
                if text.len() != range.len() {
                    return Err(SyncError::Damaged);
                }
                bytes.lock().expect("no thread panics")[range].copy_from_slice(&text);
                Ok(Vec::new())
            });
            (job.picture, job.part, got)
        };
        pool::run(work, |jobs, results| {
            let mut firsts: VecDeque<usize> = (0..missing.len()).collect();
            let mut large: VecDeque<usize> = VecDeque::new();
            let mut getting: Vec<Option<Getting>> = (0..missing.len()).map(|_| None).collect();
            let (mut used, mut running) = (0, 0);
            loop {
                while let Some(&index) = large.front() {
                    let picture = getting[index].as_mut().expect("a picture with a head");
                    let head = picture.head;
                    if used > 0 && used + head.size > MEMORY {
                        break;
                    }
                    large.pop_front();
                    used += head.size;
                    *picture.bytes.lock().expect("no thread panics") = vec![0; head.size];
                    let parts = head.parts();
                    picture.left = parts;
                    running += parts;
                    for part in 1..=parts {
                        let name = super::part(&names[index], part);
                        let into = Some((picture.bytes.clone(), head.range(part)));
                        let job = Job {
                            name,
                            picture: index,
                            part,
                            into,
                        };
                        jobs.send(job).expect(RUNNING);
                    }
                }
                // A large picture that waits comes before the next pictures.
                while large.is_empty()
                    && let Some(&index) = firsts.front()
                {
                    if used > 0 && used + PART > MEMORY {
                        break;
                    }
                    firsts.pop_front();
                    used += PART;
                    running += 1;
                    let name = names[index].clone();
                    let job = Job {
                        name,
                        picture: index,
                        part: 0,
                        into: None,
                    };
                    jobs.send(job).expect(RUNNING);
                }
                if running == 0 {
                    return Ok(());
                }
                if stop.load(Ordering::Relaxed) {
                    return Err(SyncError::Stopped.into());
                }
                let (index, part, got) = results.recv().expect("a thread answers each job");
                running -= 1;
                let text = got?;
                if part == 0 {
                    used -= PART;
                    let (head, inside) = Head::decode(&text)?;
                    if head.parts() == 0 {
                        keep(db, &missing[index], head.format, inside)?;
                    } else {
                        let (bytes, left) = (Bytes::default(), 0);
                        getting[index] = Some(Getting { head, bytes, left });
                        large.push_back(index);
                    }
                    continue;
                }
                let picture = getting[index].as_mut().expect("a picture with a head");
                picture.left -= 1;
                if picture.left == 0 {
                    let picture = getting[index].take().expect("a picture with a head");
                    let bytes =
                        std::mem::take(&mut *picture.bytes.lock().expect("no thread panics"));
                    keep(db, &missing[index], picture.head.format, &bytes)?;
                    used -= picture.head.size;
                }
            }
        })
    }
}

/// Keeps the picture `key` from the storage, as a row that the devices agree on, in one transaction.
fn keep(db: &mut Connection, key: &str, format: i64, bytes: &[u8]) -> Result<()> {
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction
        .prepare_cached("INSERT INTO asset (id, format, bytes) VALUES (unhex(?1), ?2, ?3)")?
        .execute((key, format, bytes))?;
    let table = TABLES.iter().find(|table| table.name == "asset");
    let table = table.expect("pictures sync");
    // The row has only the format of the picture.
    debug_assert_eq!(table.values(), ["format"]);
    let row = Row {
        table,
        key: key.to_owned(),
        values: Some(vec![Value::Integer(format)]),
    };
    mark_agreed(&transaction, &[row])?;
    transaction.commit()?;
    Ok(())
}
