//! What: This file is responsible for the place of this device in the log. It reads and saves the number
//! and the fingerprint of the last entry that the device took, and the id of the device.
//! Why: the storage can hide the newest entries, and nothing else shows it. A device that knows where it
//! stopped also takes each entry one time only, after a crash too.
//! How: the one row of `sync_log`. A save runs in the transaction that takes the entry, thus the place and
//! the notes always agree.

use rusqlite::{Connection, OptionalExtension as _};

use super::entry::Device;
use crate::{Result, sync::SyncError, sync::crypto::Fingerprint};

/// The place of this device in the log.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) device: Device,
    /// The number of the last entry that the device took, or 0.
    pub(super) seen: i64,
    /// The fingerprint of that entry.
    pub(super) before: Option<Fingerprint>,
    /// The size of the sealed entries up to `seen`, which decides when a device makes a copy.
    pub(super) bytes: i64,
}

impl Place {
    /// The place after the entry with the sealed bytes `sealed`.
    pub(super) fn after(self, sealed: &[u8]) -> Self {
        Self {
            seen: self.seen + 1,
            before: Some(Fingerprint::of(sealed)),
            bytes: self.bytes + sealed.len() as i64,
            ..self
        }
    }
}

/// The place of this device. Sync must be on.
pub(super) fn read(db: &Connection) -> Result<Place> {
    let place = db
        .prepare_cached("SELECT device, seen, fingerprint, bytes FROM sync_log")?
        .query_row([], |row| {
            let fingerprint: Option<[u8; 32]> = row.get(2)?;
            Ok(Place {
                device: row.get(0)?,
                seen: row.get(1)?,
                before: fingerprint.map(Fingerprint),
                bytes: row.get(3)?,
            })
        })
        .optional()?;
    Ok(place.ok_or(SyncError::Off)?)
}

/// Saves `place`, in the transaction of the caller.
pub(super) fn save(db: &Connection, place: &Place) -> Result<()> {
    let fingerprint = place.before.map(|before| before.0);
    let changed = db
        .prepare_cached(
            "UPDATE sync_log SET seen = ?1, fingerprint = ?2, bytes = ?4 WHERE device = ?3",
        )?
        .execute((place.seen, fingerprint, place.device, place.bytes))?;
    // Sync went off, or on again with a new id, since the read.
    match changed {
        1 => Ok(()),
        _ => Err(SyncError::Off.into()),
    }
}
