//! What: This file is responsible for the full copies of the notes in the storage. A copy has all the rows
//! that sync, as all the devices have them after one entry of the log. A new device reads the newest copy,
//! and then only the entries after it.
//! Why: the log only grows, because Mind never removes an entry in this slice. A device that joins after a
//! year must not read and merge each change of that year. A stop at any point must lose nothing, and a
//! half-made copy must never be used.
//! How: the copies have the numbers 1, 2, 3, and on, with no gap. Copy `n` is the parts `<folder>/copy/<n>.
//! <id>.<part>`, which are entries of `entry.rs`, and then its head `<folder>/copy/<n>`. Each row of a copy
//! has the time 0, thus an edit that a device made after it turned sync on wins over it. The head goes last,
//! and the storage lets only one device make it, thus a copy with a head is whole. It tells the last entry in
//! the copy, the fingerprint of that entry, the size of the log up to it, the random id of the parts, and
//! their number. Each object is sealed for its name, thus the storage cannot change, swap, or cut one unseen.
//! `make` makes a copy on a thread of its own when the log after the newest copy is long enough. `take` reads
//! the newest copy on a device that took no entry. A device finds the newest copy with a search over the
//! heads: it doubles the number until no head is there, and then halves the gap.

mod make;
mod take;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension as _};

pub(super) use self::make::{result, start};
use super::{Syncer, place::Place};
use crate::{
    Result,
    sync::{SyncError, crypto::Fingerprint, crypto::Key, remote::Remote},
};

/// The most bytes in one part of a copy before the seal. One row can make a part longer.
const PART: usize = 4 * 1024 * 1024;

/// The fewest entries after the newest copy that make the next copy. A device that joins reads at most
/// about this number of short entries after the copy.
pub(super) const ENTRIES: i64 = 1_000;

/// The copies together are at most this many times as large as the log. A copy waits until the entries after
/// the newest copy are at least this part of its size. With typing, a log grows by about 1 MB each day, thus
/// the copies grow by at most about 1 GB each month. A device that joins then reads at most about 8,400
/// short entries after the copy of a library of 86 MB, and 1,000 for a smaller one.
const SHARE: i64 = 32;

/// The version of the head of a copy. A device stops at a version that it does not know.
const VERSION: u8 = 1;

/// What the head of a copy tells.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Head {
    /// The last entry in the copy.
    seen: i64,
    /// The fingerprint of that entry, which the entry after it names.
    before: Fingerprint,
    /// The size of the sealed entries up to `seen`.
    bytes: i64,
    /// The random id in the names of the parts.
    id: [u8; 16],
    /// The number of parts.
    parts: i64,
    /// The size of the sealed parts.
    size: i64,
}

impl Head {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![VERSION];
        bytes.extend_from_slice(&self.seen.to_le_bytes());
        bytes.extend_from_slice(&self.before.0);
        bytes.extend_from_slice(&self.bytes.to_le_bytes());
        bytes.extend_from_slice(&self.id);
        bytes.extend_from_slice(&self.parts.to_le_bytes());
        bytes.extend_from_slice(&self.size.to_le_bytes());
        bytes
    }

    fn decode(text: &[u8]) -> Result<Self, SyncError> {
        // The seal covers the head, thus another version comes from a newer Mind.
        if text.first() != Some(&VERSION) {
            return Err(SyncError::NewerFormat);
        }
        if text.len() != 1 + 8 + 32 + 8 + 16 + 8 + 8 {
            return Err(SyncError::Damaged);
        }
        let number = |at: usize| i64::from_le_bytes(text[at..at + 8].try_into().expect("8 bytes"));
        Ok(Self {
            seen: number(1),
            before: Fingerprint(text[9..41].try_into().expect("32 bytes")),
            bytes: number(41),
            id: text[49..65].try_into().expect("16 bytes"),
            parts: number(65),
            size: number(73),
        })
    }
}

/// What this device knows of the copies, from `sync_log`.
#[derive(Debug, Clone, Copy)]
struct Known {
    /// The number of the newest copy, or 0.
    copy: i64,
    /// The last entry in it, the size of the log up to that entry, and the size of the copy.
    seen: i64,
    bytes: i64,
    size: i64,
    /// The parts of the copy that this device took while it joins.
    taken: i64,
}

impl Known {
    /// Whether this device at `place` makes the next copy: the entries after the newest copy are at least
    /// `entries`, and large enough for the storage that the copy takes.
    fn due(self, place: &Place, entries: i64) -> bool {
        place.seen - self.seen >= entries && SHARE * (place.bytes - self.bytes) >= self.size
    }
}

/// What this device knows of the copies. Sync must be on.
fn known(db: &Connection) -> Result<Known> {
    let known = db
        .prepare_cached("SELECT copy, copy_seen, copy_bytes, copy_size, copy_taken FROM sync_log")?
        .query_row([], |row| {
            Ok(Known {
                copy: row.get(0)?,
                seen: row.get(1)?,
                bytes: row.get(2)?,
                size: row.get(3)?,
                taken: row.get(4)?,
            })
        })
        .optional()?;
    Ok(known.ok_or(SyncError::Off)?)
}

/// Saves that the copy `copy` with `head` is there, and that this device took `taken` of its parts. It changes
/// nothing when sync went off or on again since `device` was read, or when this device knows a newer copy.
fn learn(db: &Connection, device: &[u8], copy: i64, head: &Head, taken: i64) -> Result<bool> {
    let changed = db
        .prepare_cached(
            "UPDATE sync_log SET copy = ?2, copy_seen = ?3, copy_bytes = ?4, copy_size = ?5, \
             copy_taken = ?6 WHERE device = ?1 AND copy <= ?2",
        )?
        .execute((device, copy, head.seen, head.bytes, head.size, taken))?;
    Ok(changed == 1)
}

/// The name of the head of the copy `copy` in `folder`.
fn head_name(folder: &str, copy: i64) -> String {
    format!("{folder}/copy/{copy}")
}

/// The name of the part `part`, from 1, of the copy with the head `head` and the id `id`. A name with no `/`
/// after the name of the head lets a storage with folders keep both.
fn part_name(head: &str, id: &[u8; 16], part: i64) -> String {
    format!("{head}.{}.{part}", crate::sync::rows::hex(id))
}

/// The head of the copy `copy`, or `None` when it is not there.
fn head(remote: &Remote, key: &Key, folder: &str, copy: i64) -> Result<Option<Head>, SyncError> {
    let name = head_name(folder, copy);
    let Some(sealed) = remote.get(&name)? else {
        return Ok(None);
    };
    Head::decode(&key.open_owned(&name, None, sealed)?).map(Some)
}

/// The newest copy after the copy `known`, with its number, or `None` when there is none. The copies have no
/// gap, thus a search over the numbers finds it with few requests.
fn newer(
    remote: &Remote,
    key: &Key,
    folder: &str,
    known: i64,
) -> Result<Option<(i64, Head)>, SyncError> {
    let (mut found, mut low, mut step) = (None, known, 1);
    // `low` is there, or is `known`, and `high` is not there.
    let mut high = loop {
        let number = low + step;
        match head(remote, key, folder, number)? {
            Some(head) => {
                found = Some((number, head));
                (low, step) = (number, step * 2);
            }
            None => break number,
        }
    };
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        match head(remote, key, folder, middle)? {
            Some(head) => {
                found = Some((middle, head));
                low = middle;
            }
            None => high = middle,
        }
    }
    Ok(found)
}

impl Syncer {
    /// Whether this device makes the next copy now.
    pub(in crate::sync::log) fn copy_due(&self) -> Result<bool> {
        let place = super::place::read(&self.db)?;
        Ok(known(&self.db)?.due(&place, self.copy_entries))
    }

    /// Makes a copy after `entries` entries in place of `ENTRIES`, thus a test needs few entries.
    #[cfg(any(test, feature = "test-server"))]
    pub fn copy_every(&mut self, entries: i64) {
        self.copy_entries = entries;
    }

    /// Waits for the copy that a thread makes, and gives its result.
    #[cfg(any(test, feature = "test-server"))]
    pub fn wait_copy(&mut self) -> Result<()> {
        self.copier.take().map_or(Ok(()), result)
    }

    /// The copy that a device with no entry starts from: the copy that it took in part before a stop, or
    /// else the newest copy. It gives the number, the head, and the parts taken.
    fn copy_to_take(&self, known: Known) -> Result<Option<(i64, Head, i64)>> {
        // A newer copy does not remove the rows of the parts taken, thus this device finishes the copy
        // that it started, and then reads the entries after it.
        if known.taken > 0 {
            // The storage keeps each copy, thus a copy that this device read must stay there.
            let head = head(&self.remote, &self.key, &self.folder, known.copy)?;
            let head = head.ok_or(SyncError::Lost)?;
            return Ok(Some((known.copy, head, known.taken)));
        }
        Ok(newer(&self.remote, &self.key, &self.folder, known.copy)?
            .map(|(copy, head)| (copy, head, 0)))
    }
}
