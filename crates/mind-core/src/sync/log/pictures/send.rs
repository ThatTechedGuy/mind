//! What: This file is responsible for the send of the pictures of an entry. It puts each picture in the
//! storage before the entry that has its row.
//! Why: a device that takes the entry must be able to get each picture that its blocks use. A stop at any
//! point must lose nothing, and must not send again a part that the storage has.
//! How: the thread that leads reads a picture from the file when it has room in `MEMORY`, and gives one job
//! for each object to `pool`. A thread seals the object and makes it. The storage refuses an object of more
//! than 64 KiB that it has before the bytes go, thus a send after a stop costs one short request for each
//! part that is there. The first object of a large picture goes after all its parts. The upload holds no
//! transaction, thus the app saves while it waits.

use std::{
    collections::VecDeque,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rusqlite::OptionalExtension as _;

use super::{Head, MEMORY, facts};
use crate::{
    Result,
    sync::{
        SyncError,
        log::{
            Syncer,
            pool::{self, RUNNING},
        },
    },
};

/// One object to make: the bytes `range` of `text`.
struct Job {
    name: String,
    /// The place of the picture in the list of the send.
    picture: usize,
    text: Arc<Vec<u8>>,
    range: Range<usize>,
}

/// A picture that the send started.
struct Sending {
    head: Head,
    /// The objects that are not made yet.
    left: usize,
    /// Whether the first object is on its way, after the parts.
    last: bool,
}

impl Syncer {
    /// Puts the pictures `keys` in the storage. It returns false when one of them went from the file since the
    /// read of its row, thus the caller reads the rows again.
    pub(in crate::sync::log) fn send_pictures(&self, keys: &[String]) -> Result<bool> {
        if keys.is_empty() {
            return Ok(true);
        }
        let mut heads = Vec::with_capacity(keys.len());
        for key in keys {
            let Some((format, size)) = facts(&self.db, key)? else {
                return Ok(false);
            };
            heads.push(Head { format, size });
        }
        let names: Vec<String> = keys.iter().map(|key| self.picture(key)).collect();
        let (remote, key, db, stop) = (&self.remote, &self.key, &self.db, &self.stop);
        let work = |job: Job, _: &AtomicBool| {
            let sealed = key.seal(&job.name, None, &job.text[job.range]);
            (job.picture, remote.make(&job.name, &sealed))
        };
        pool::run(work, |jobs, results| {
            let mut waiting: VecDeque<usize> = (0..keys.len()).collect();
            let mut sending: Vec<Option<Sending>> = (0..keys.len()).map(|_| None).collect();
            let (mut used, mut running) = (0, 0);
            loop {
                while let Some(&index) = waiting.front() {
                    let head = heads[index];
                    if used > 0 && used + head.size > MEMORY {
                        break;
                    }
                    waiting.pop_front();
                    let parts = head.parts();
                    // A small picture goes after its head in one object.
                    let mut text = match parts {
                        0 => head.encode(),
                        _ => Vec::new(),
                    };
                    let read = db
                        .prepare_cached("SELECT bytes FROM asset WHERE id = unhex(?1)")?
                        .query_row([&keys[index]], |row| {
                            text.extend_from_slice(row.get_ref(0)?.as_blob()?);
                            Ok(())
                        })
                        .optional()?;
                    if read.is_none() {
                        return Ok(false);
                    }
                    let text = Arc::new(text);
                    used += head.size;
                    let job = |name, range| Job {
                        name,
                        picture: index,
                        text: text.clone(),
                        range,
                    };
                    if parts == 0 {
                        let job = job(names[index].clone(), 0..text.len());
                        jobs.send(job).expect(RUNNING);
                    }
                    for part in 1..=parts {
                        let job = job(super::part(&names[index], part), head.range(part));
                        jobs.send(job).expect(RUNNING);
                    }
                    let left = parts.max(1);
                    running += left;
                    let last = parts == 0;
                    sending[index] = Some(Sending { head, left, last });
                }
                if running == 0 {
                    return Ok(true);
                }
                if stop.load(Ordering::Relaxed) {
                    return Err(SyncError::Stopped.into());
                }
                let (index, made) = results.recv().expect("a thread answers each job");
                running -= 1;
                made?;
                let picture = sending[index].as_mut().expect("a picture that started");
                picture.left -= 1;
                if picture.left > 0 {
                    continue;
                }
                // The memory of a large picture is free after its parts.
                if !picture.last || picture.head.parts() == 0 {
                    used -= picture.head.size;
                }
                if !picture.last {
                    let head = picture.head;
                    (picture.left, picture.last) = (1, true);
                    running += 1;
                    let (name, text) = (names[index].clone(), Arc::new(head.encode()));
                    let range = 0..text.len();
                    let job = Job {
                        name,
                        picture: index,
                        text,
                        range,
                    };
                    jobs.send(job).expect(RUNNING);
                }
            }
        })
    }
}
