//! What: This file is responsible for the pictures of the sync. Each picture goes to the storage as
//! encrypted objects of its own, not in an entry of the log. This file gives the names and the bytes of
//! these objects.
//! Why: a picture can have 20 MB, and an entry must stay small and quick. A device sends a picture before
//! the entry that has its row, thus each device can get the picture of each block that it takes. The
//! storage keeps each picture, thus a device that removed a picture gets it again when a block of
//! another device uses it.
//! How: the object `<folder>/pictures/<name>` has the format and the size of the picture. A picture of at
//! most `PART` bytes is in that object too. A larger one is in the parts `<name>.1`, `<name>.2`, and on,
//! each of `PART` bytes but the last, and its first object comes after all its parts. Thus a cut line
//! loses one part at most, and a device that has the first object can get all the parts. `Key::hide` gives
//! the name, and each object is sealed for its name, thus the storage cannot read, change, or swap one.
//! `send` sends the pictures of an entry, and `receive` gets them, many at the same time, with `pool`.
//! Each one keeps at most `MEMORY` bytes of pictures in memory, and one part more for each thread.

mod pool;
mod receive;
mod send;
#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension as _, types::Value};

use super::Syncer;
use crate::{
    MAX_ASSET_BYTES,
    sync::{
        SyncError,
        rows::{Row, column, hex},
    },
};

/// The most bytes of a picture in one object. A cut line sends one part again at most. A change of it needs a
/// new `VERSION`.
const PART: usize = 4 * 1024 * 1024;

/// The most bytes of pictures that a send or a receive keeps in memory, but for one larger picture. Each
/// thread also has the part that it sends or gets.
const MEMORY: usize = 64 * 1024 * 1024;

/// The most bytes of pictures in one entry, but for one larger picture. A round takes the entries of the
/// other devices between two entries, thus a long send of pictures does not hold back their changes.
const ENTRY: usize = 64 * 1024 * 1024;

/// The panic of a lead that gives a job after the threads ended, which `pool::run` does not let happen.
const RUNNING: &str = "the threads run until the lead returns";

/// The version of the first object of a picture. A device stops at a version that it does not know.
const VERSION: u8 = 1;

/// The bytes of the first object before the picture: the version, the format, and the size.
const HEAD: usize = 1 + 8 + 8;

/// What the first object of a picture tells.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Head {
    /// The code of `AssetFormat`.
    format: i64,
    /// The bytes of the picture.
    size: usize,
}

impl Head {
    /// The number of parts, or 0 when the picture is in the first object.
    fn parts(self) -> usize {
        match self.size <= PART {
            true => 0,
            false => self.size.div_ceil(PART),
        }
    }

    /// The bytes of the part `index`, from 1.
    fn range(self, index: usize) -> std::ops::Range<usize> {
        let start = (index - 1) * PART;
        start..self.size.min(start + PART)
    }

    /// The bytes of the first object before the picture.
    fn encode(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEAD);
        bytes.push(VERSION);
        bytes.extend_from_slice(&self.format.to_le_bytes());
        bytes.extend_from_slice(&(self.size as u64).to_le_bytes());
        bytes
    }

    /// The head of the first object `text`, and the picture in it, if any.
    fn decode(text: &[u8]) -> Result<(Self, &[u8]), SyncError> {
        let (head, rest) = text.split_at_checked(HEAD).ok_or(SyncError::Damaged)?;
        if head[0] != VERSION {
            return Err(SyncError::NewerFormat);
        }
        let number = |at: usize| u64::from_le_bytes(head[at..at + 8].try_into().expect("8 bytes"));
        let head = Self {
            format: number(1) as i64,
            size: number(9) as usize,
        };
        // A newer Mind can keep larger pictures.
        if head.size > MAX_ASSET_BYTES {
            return Err(SyncError::NewerFormat);
        }
        let inside = match head.parts() {
            0 => head.size,
            _ => 0,
        };
        if rest.len() != inside {
            return Err(SyncError::Damaged);
        }
        Ok((head, rest))
    }
}

impl Syncer {
    /// The name of the first object of the picture `key`.
    fn picture(&self, key: &str) -> String {
        format!("{}/pictures/{}", self.folder, self.key.hide(key))
    }
}

/// The name of the part `index`, from 1, of the picture whose first object is `first`.
fn part(first: &str, index: usize) -> String {
    format!("{first}.{index}")
}

/// The keys of the pictures that `rows` have or use.
pub(super) fn used(rows: &[Row]) -> Vec<String> {
    let mut keys = Vec::new();
    for row in rows {
        let Some(values) = &row.values else {
            continue;
        };
        match row.table.name {
            "asset" => keys.push(row.key.clone()),
            "block" => {
                if let Value::Blob(id) = &values[column(row.table, "asset")] {
                    keys.push(hex(id));
                }
            }
            _ => {}
        }
    }
    keys
}

/// The number of the first rows of `rows` whose pictures have at most `ENTRY` bytes, with one picture at
/// least. A picture that went counts as no bytes.
pub(super) fn fit(db: &Connection, rows: &[Row]) -> rusqlite::Result<usize> {
    let mut bytes = 0;
    for (index, row) in rows.iter().enumerate() {
        if row.table.name != "asset" || row.values.is_none() {
            continue;
        }
        let size = facts(db, &row.key)?.map_or(0, |(_, size)| size);
        if bytes > 0 && bytes + size > ENTRY {
            return Ok(index);
        }
        bytes += size;
    }
    Ok(rows.len())
}

/// The format and the size of the picture `key`, or `None` when it is not there.
fn facts(db: &Connection, key: &str) -> rusqlite::Result<Option<(i64, usize)>> {
    db.prepare_cached("SELECT format, length(bytes) FROM asset WHERE id = unhex(?1)")?
        .query_row([key], |row| {
            Ok((row.get(0)?, row.get::<_, i64>(1)? as usize))
        })
        .optional()
}
