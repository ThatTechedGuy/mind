//! What: This file is responsible for the list of the changes that met in a merge of sync. It keeps each one,
//! reads the list for the app, and forgets the ones that the user saw.
//! Why: a merge keeps the work of both devices, but a value can lose, a page can come back, or a move can go
//! back. The user must be able to see what happened and find the other version.
//! How: one row of `sync_conflict` for each change that met. The merge writes the rows in the transaction of
//! the entry, thus the list and the notes always agree. The list stays on this device.

use mind_editor::BlockId;
use rusqlite::{Connection, params_from_iter, types::Value};
use uuid::Uuid;

use crate::{PageId, VersionId, sync::rows::hex};

/// What happened when a change of this device met a change of another device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Met {
    /// Both devices changed one block, or one table, of a page. The page has the work of both, and both whole
    /// versions are in its history.
    Merged,
    /// Both devices changed one value, such as a title, an icon, a place, or a value of a database. The newest
    /// change stays.
    Newest,
    /// One device removed a page, a line, or a field that the other device changed. It came back whole.
    CameBack,
    /// One device moved a page to the Trash, and the other device changed it. It stays in the Trash.
    Trashed,
    /// Each device moved a page into the other page. The move that came first stays, and this one went
    /// back.
    MovedBack,
    /// The page that this page was in went on the other device. This page is at the top level now.
    MovedOut,
}

impl Met {
    /// The code in the database. A code never changes.
    fn code(self) -> i64 {
        match self {
            Self::Merged => 1,
            Self::Newest => 2,
            Self::CameBack => 3,
            Self::Trashed => 4,
            Self::MovedBack => 5,
            Self::MovedOut => 6,
        }
    }

    fn from_code(code: i64) -> Option<Self> {
        let all = [
            Self::Merged,
            Self::Newest,
            Self::CameBack,
            Self::Trashed,
            Self::MovedBack,
            Self::MovedOut,
        ];
        all.into_iter().find(|met| met.code() == code)
    }
}

/// A change of this device that met a change of another device.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// The id of the item of the list.
    pub id: Uuid,
    /// What happened.
    pub met: Met,
    /// The time of the merge, in milliseconds of the clock of the storage.
    pub at: i64,
    /// The page that the user sees, if any. It can be gone.
    pub page: Option<PageId>,
    /// The block of a `Met::Merged`, when the devices changed the same block.
    pub block: Option<BlockId>,
    /// The table of the row, such as "page" or "field_value".
    pub table: String,
    /// The column of a `Met::Newest`, such as "title".
    pub column: Option<String>,
    /// The value of a `Met::Newest` that lost, as text. An id is a UUID.
    pub other: Option<String>,
    /// The version of the other device in the history of the page, for a `Met::Merged`.
    pub version: Option<VersionId>,
}

/// A change that met, as the merge keeps it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Note {
    pub(crate) met: Met,
    pub(crate) page: Option<Uuid>,
    pub(crate) table: &'static str,
    /// The key of the row, in hexadecimal digits.
    pub(crate) key: String,
    pub(crate) column: Option<&'static str>,
    pub(crate) other: Option<Value>,
    pub(crate) version: Option<Uuid>,
}

/// Keeps `notes`, made at `at` in the clock of the storage. The caller has the transaction.
pub(crate) fn keep(db: &Connection, notes: &[Note], at: i64) -> rusqlite::Result<()> {
    let mut insert = db.prepare_cached(
        "INSERT INTO sync_conflict \
         (id, made_at, reason, page_id, kind, key, name, other, version_id) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    for note in notes {
        insert.execute(params_from_iter([
            Value::Blob(Uuid::now_v7().as_bytes().to_vec()),
            Value::Integer(at),
            Value::Integer(note.met.code()),
            id(note.page),
            Value::Text(note.table.to_owned()),
            Value::Text(note.key.clone()),
            note.column
                .map_or(Value::Null, |name| Value::Text(name.into())),
            note.other.clone().unwrap_or(Value::Null),
            id(note.version),
        ]))?;
    }
    Ok(())
}

fn id(id: Option<Uuid>) -> Value {
    id.map_or(Value::Null, |id| Value::Blob(id.as_bytes().to_vec()))
}

/// All the changes that met, the newest first.
pub(crate) fn list(db: &Connection) -> rusqlite::Result<Vec<Conflict>> {
    let mut rows = db.prepare_cached(
        "SELECT id, reason, made_at, page_id, kind, key, name, other, version_id \
         FROM sync_conflict ORDER BY made_at DESC, id DESC",
    )?;
    let found = rows.query_map([], |row| {
        let table: String = row.get(4)?;
        let key: String = row.get(5)?;
        let block = (table == "block")
            .then(|| Uuid::try_parse(&key).ok().map(BlockId::from_uuid))
            .flatten();
        Ok(Conflict {
            id: row.get(0)?,
            // A newer Mind can keep a reason that this one does not know: it shows as a merge.
            met: Met::from_code(row.get(1)?).unwrap_or(Met::Merged),
            at: row.get(2)?,
            page: row.get::<_, Option<Uuid>>(3)?.map(PageId),
            block,
            table,
            column: row.get(6)?,
            other: text(row.get(7)?),
            version: row.get::<_, Option<Uuid>>(8)?.map(VersionId),
        })
    })?;
    found.collect()
}

/// Forgets the changes `ids` of the list. The caller has the transaction.
pub(crate) fn forget(db: &Connection, ids: &[Uuid]) -> rusqlite::Result<()> {
    let mut remove = db.prepare_cached("DELETE FROM sync_conflict WHERE id = ?1")?;
    for id in ids {
        remove.execute([id])?;
    }
    Ok(())
}

/// A value as the user can read it. An id of 16 bytes is a UUID.
fn text(value: Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::Integer(number) => Some(number.to_string()),
        Value::Real(number) => Some(number.to_string()),
        Value::Text(text) => Some(text),
        Value::Blob(bytes) => Some(match Uuid::from_slice(&bytes) {
            Ok(id) => id.to_string(),
            Err(_) => hex(&bytes),
        }),
    }
}
