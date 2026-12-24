//! What: This file is responsible for the read of a full copy on a new device. It gets the parts of the
//! newest copy and takes them in their order.
//! Why: a device that joins must not read each entry of a long log. A stop at any point must lose nothing,
//! and the device must go on with the entries after the copy and end with the same notes as the others.
//! How: it gets up to `PARALLEL` parts at the same time with `log::pool`, and opens and reads each one in its
//! turn, thus few parts are in memory. It takes the parts in their order, as entries of another device, thus
//! `merge` keeps the notes of this device on top, and the pictures come first. Each part is one transaction,
//! which also saves the number of parts
//! taken, thus the app saves between two parts, and a restart goes on with the next part. The transaction of
//! the last part also saves the place of the device after the copy. A page never comes before its parent in
//! a copy, thus each part can go in by itself.

use std::{collections::BTreeMap, sync::atomic::Ordering};

use rusqlite::Connection;

use super::{Head, head_name, known, learn, part_name};
use crate::{
    Result,
    sync::{
        SyncError,
        log::{
            Syncer, entry,
            place::{self, Place},
            pool::{self, RUNNING},
        },
        remote::PARALLEL,
    },
};

impl Syncer {
    /// Takes the newest copy when this device took no entry yet. It does nothing when there is no copy.
    pub(in crate::sync::log) fn take_copy(&mut self) -> Result<()> {
        let place = place::read(&self.db)?;
        if place.seen != 0 {
            return Ok(());
        }
        let Some((copy, head, taken)) = self.copy_to_take(known(&self.db)?)? else {
            return Ok(());
        };
        let name = head_name(&self.folder, copy);
        let (remote, key) = (self.remote.clone(), self.key.clone());
        // A part in memory has fewer bytes before the lead reads its rows.
        let work = |part: i64, _: &_| (part, remote.get(&part_name(&name, &head.id, part)));
        pool::run(work, |jobs, results| {
            let (mut asked, mut next) = (taken, taken + 1);
            // A part that failed fails in its turn, thus the parts before it go in.
            let mut came: BTreeMap<i64, Result<Option<Vec<u8>>, SyncError>> = BTreeMap::new();
            while next <= head.parts {
                // At most `PARALLEL` parts wait in memory for their turn.
                while asked < head.parts && asked < next + PARALLEL as i64 {
                    asked += 1;
                    jobs.send(asked).expect(RUNNING);
                }
                let (part, got) = results.recv().expect("a thread answers each job");
                came.insert(part, got);
                while let Some(got) = came.remove(&next) {
                    // The head names each part, thus a part that is not there is a damaged copy.
                    let part = part_name(&name, &head.id, next);
                    let text = key.open_owned(&part, None, got?.ok_or(SyncError::Damaged)?)?;
                    let entry = entry::decode(&text)?;
                    drop(text);
                    if self.stop.load(Ordering::Relaxed) {
                        return Err(SyncError::Stopped.into());
                    }
                    let last = next == head.parts;
                    let save = |db: &Connection| save(db, &place, copy, &head, next, last);
                    self.take_entry(&entry, place.device, &save)?;
                    next += 1;
                }
            }
            Ok(())
        })
    }
}

/// Saves that this device at `place` took the part `part` of the copy `copy`. After the last part, the device
/// is at the last entry of the copy.
fn save(
    db: &Connection,
    place: &Place,
    copy: i64,
    head: &Head,
    part: i64,
    last: bool,
) -> Result<()> {
    if !learn(db, &place.device, copy, head, part)? {
        return Err(SyncError::Off.into());
    }
    if !last {
        return Ok(());
    }
    let after = Place {
        seen: head.seen,
        before: Some(head.before),
        bytes: head.bytes,
        ..*place
    };
    place::save(db, &after)
}
