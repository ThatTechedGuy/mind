//! What: This file is responsible for the bytes of an entry of the log. It writes the rows of a send as
//! bytes, and reads them back.
//! Why: the entries go to devices that can have another version of Mind. An entry must be small, quick to
//! read, and keep each value exactly, such as the bytes of a style and the type of a number. The bytes of a
//! picture are not in an entry.
//! How: a version byte, the id of the device that made the entry, and then the rows until the end. A row is
//! the name of its table, its key, the time of its change in the clock of the storage, and its values, each
//! with a byte for its type. `encode` stops before a row
//! that makes the entry too long, but never inside the pages, which must come together.

use rusqlite::types::Value;

use crate::sync::{
    SyncError,
    rows::Row,
    tables::{TABLES, Table},
};

/// The version of the bytes of an entry. A device stops at a version that it does not know.
const VERSION: u8 = 3;

/// The id of a device, which is random.
pub(super) type Device = [u8; 16];

/// The content of an entry.
#[derive(Debug, PartialEq)]
pub(super) struct Entry {
    /// The device that made the entry.
    pub(super) device: Device,
    pub(super) rows: Vec<Row>,
    /// The time of the change of each row, in milliseconds of the clock of the storage.
    pub(super) times: Vec<i64>,
}

/// The bytes of an entry of `device` with the first rows of `rows`, each changed at its time of `times`, and
/// the number of rows in it. The bytes stop before the row that makes them longer than `target`, except for
/// the first row and the rows of a table that refers to itself.
pub(super) fn encode(
    device: Device,
    rows: &[Row],
    times: &[i64],
    target: usize,
) -> (Vec<u8>, usize) {
    let mut bytes = vec![VERSION];
    bytes.extend_from_slice(&device);
    for (index, (row, time)) in rows.iter().zip(times).enumerate() {
        let end = bytes.len();
        put_row(&mut bytes, row, *time);
        // shortcut: the unsent pages go in one entry, which fails above 64 MiB, about 300,000 new pages;
        // split them in the order of the tree if a device can have so many.
        let in_group =
            index > 0 && row.table.refers_to_itself && rows[index - 1].table == row.table;
        if bytes.len() > target && index > 0 && !in_group {
            bytes.truncate(end);
            return (bytes, index);
        }
    }
    (bytes, rows.len())
}

/// The entry in `bytes`, which `encode` made.
pub(super) fn decode(bytes: &[u8]) -> Result<Entry, SyncError> {
    let mut reader = Reader(bytes);
    // The seal covers the entry, thus another byte comes from a newer Mind.
    if reader.byte()? != VERSION {
        return Err(SyncError::NewerFormat);
    }
    let device = reader.take(16)?.try_into().expect("16 bytes");
    let (mut rows, mut times) = (Vec::new(), Vec::new());
    while !reader.0.is_empty() {
        let (row, time) = reader.row()?;
        rows.push(row);
        times.push(time);
    }
    Ok(Entry {
        device,
        rows,
        times,
    })
}

fn put_row(bytes: &mut Vec<u8>, row: &Row, time: i64) {
    for text in [row.table.name, &row.key] {
        bytes.push(text.len() as u8);
        bytes.extend_from_slice(text.as_bytes());
    }
    bytes.extend_from_slice(&time.to_le_bytes());
    let Some(values) = &row.values else {
        bytes.push(0);
        return;
    };
    bytes.push(1);
    bytes.push(values.len() as u8);
    for value in values {
        match value {
            Value::Null => bytes.push(0),
            Value::Integer(number) => {
                bytes.push(1);
                bytes.extend_from_slice(&number.to_le_bytes());
            }
            Value::Real(number) => {
                bytes.push(2);
                bytes.extend_from_slice(&number.to_le_bytes());
            }
            Value::Text(text) => put_long(bytes, 3, text.as_bytes()),
            Value::Blob(blob) => put_long(bytes, 4, blob),
        }
    }
}

/// Puts the type `kind`, the length of `part`, and `part`.
fn put_long(bytes: &mut Vec<u8>, kind: u8, part: &[u8]) {
    bytes.push(kind);
    // An entry has at most 64 MiB.
    bytes.extend_from_slice(&(part.len() as u32).to_le_bytes());
    bytes.extend_from_slice(part);
}

/// The bytes that are not read yet.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, length: usize) -> Result<&[u8], SyncError> {
        let (part, rest) = self.0.split_at_checked(length).ok_or(SyncError::Damaged)?;
        self.0 = rest;
        Ok(part)
    }

    fn byte(&mut self) -> Result<u8, SyncError> {
        Ok(self.take(1)?[0])
    }

    fn eight(&mut self) -> Result<[u8; 8], SyncError> {
        Ok(self.take(8)?.try_into().expect("8 bytes"))
    }

    fn text(&mut self, length: usize) -> Result<String, SyncError> {
        let bytes = self.take(length)?.to_vec();
        String::from_utf8(bytes).map_err(|_| SyncError::Damaged)
    }

    fn long(&mut self) -> Result<&[u8], SyncError> {
        let length = u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes"));
        self.take(length as usize)
    }

    fn row(&mut self) -> Result<(Row, i64), SyncError> {
        let length = self.byte()?.into();
        let name = self.text(length)?;
        // A newer Mind can sync a table that this one does not know.
        let table: &'static Table = TABLES
            .iter()
            .find(|table| table.name == name)
            .ok_or(SyncError::NewerFormat)?;
        let length = self.byte()?.into();
        let key = self.text(length)?;
        let is_key = key.len() == 32 * table.key.len()
            && key
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'A'..=b'F'));
        if !is_key {
            return Err(SyncError::Damaged);
        }
        let time = i64::from_le_bytes(self.eight()?);
        let values = match self.byte()? {
            0 => None,
            1 => Some(self.values(table)?),
            _ => return Err(SyncError::Damaged),
        };
        Ok((Row { table, key, values }, time))
    }

    fn values(&mut self, table: &Table) -> Result<Vec<Value>, SyncError> {
        // shortcut: a version with other columns is refused, also an older one. Send the names of the
        // columns when a version of Mind changes the columns of a table.
        if usize::from(self.byte()?) != table.values().len() {
            return Err(SyncError::NewerFormat);
        }
        let values = (0..table.values().len()).map(|_| {
            Ok(match self.byte()? {
                0 => Value::Null,
                1 => Value::Integer(i64::from_le_bytes(self.eight()?)),
                2 => Value::Real(f64::from_le_bytes(self.eight()?)),
                3 => {
                    let bytes = self.long()?.to_vec();
                    Value::Text(String::from_utf8(bytes).map_err(|_| SyncError::Damaged)?)
                }
                4 => Value::Blob(self.long()?.to_vec()),
                _ => return Err(SyncError::Damaged),
            })
        });
        values.collect()
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::types::Value;

    use super::{decode, encode};
    use crate::sync::{SyncError, rows::Row, tables::TABLES};

    fn row(table: usize, key: char, values: Option<Vec<Value>>) -> Row {
        let table = &TABLES[table];
        let key = key.to_string().repeat(32 * table.key.len());
        Row { table, key, values }
    }

    /// Each type of value comes back exactly, also a removal and a long text. A cut, a byte of a newer
    /// version, and a key that is no key are refused. A long entry stops before a row, but not inside the
    /// pages.
    #[test]
    fn an_entry_gives_back_its_rows() {
        let person = row(0, 'A', Some(vec![Value::Text("Sam Lee".into())]));
        let mut page = vec![Value::Null; TABLES[1].values().len()];
        page[0] = Value::Text("ü".repeat(70_000));
        page[1] = Value::Integer(-3);
        page[2] = Value::Real(1.5);
        page[5] = Value::Blob(vec![0, 255]);
        let pages = [row(1, 'B', Some(page.clone())), row(1, 'C', Some(page))];
        let removed = row(7, 'D', None);
        let rows = [&[person.clone()][..], &pages, &[removed]].concat();

        // A time before 1970 also comes back.
        let times = [1_767_225_600_123, -5, 0, i64::MAX];
        let (bytes, count) = encode([7; 16], &rows, &times, usize::MAX);
        assert_eq!(count, 4);
        let entry = decode(&bytes).unwrap();
        assert_eq!(
            (entry.device, entry.rows, entry.times),
            ([7; 16], rows.clone(), times.to_vec())
        );
        for end in 1..bytes.len() {
            // A cut between two rows is a shorter entry, which the seal finds.
            if let Ok(entry) = decode(&bytes[..end]) {
                assert!(entry.rows.len() < 4, "end {end}");
            }
        }
        let mut newer = bytes.clone();
        newer[0] = 4;
        assert!(matches!(decode(&newer), Err(SyncError::NewerFormat)));
        let mut bad_key = encode([7; 16], std::slice::from_ref(&person), &times, usize::MAX).0;
        // After the key: the time, the byte of a row that is there, the number of values, and the name.
        let at = bad_key.len() - (8 + 1 + 1 + 1 + 4 + "Sam Lee".len()) - 32;
        bad_key[at] = b'a';
        assert!(matches!(decode(&bad_key), Err(SyncError::Damaged)));

        // The pages stay together, and the first row always goes.
        assert_eq!(encode([7; 16], &rows, &times, 1).1, 1);
        assert_eq!(encode([7; 16], &rows[1..], &times, 1).1, 2);
        let short = encode([7; 16], &rows[..1], &times, usize::MAX).0.len();
        assert_eq!(encode([7; 16], &rows, &times, short + 1).1, 1);
    }
}
