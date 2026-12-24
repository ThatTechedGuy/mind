//! What: This file is responsible for the rows that sync sends and gets. It reads the rows that changed,
//! marks the rows that the other devices have, and writes the rows of another device.
//! Why: the send and the receive need the marks of the triggers, but no SQL of their own. They have no
//! network or encryption here, thus these rules have tests with no server.
//! How: `unsent` reads a batch of marked rows, each with its value now and its agreed version. A row that
//! is back at its agreed version needs no send, and loses its mark. `mark_agreed` makes the sent versions
//! the agreed ones: a row with no change since the read loses its mark. `apply` writes the rows of another
//! device, which are then agreed, thus it marks nothing. `put` writes the rows of a merge in the same way, as
//! changes of this device. A row of this device that has the order key of a row
//! that comes moves out of its way. `change` gives the unsent change of one row. Each call runs in the
//! transaction of the caller.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params_from_iter, types::Value};

use crate::pages::rules::order_keys::key_between;

use super::{
    marks::all,
    order,
    tables::{TABLES, Table},
};

/// A row of a table that syncs, as one device has it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) table: &'static Table,
    /// The hexadecimal digits of the key, as `hex()` of SQLite gives them.
    pub(crate) key: String,
    /// The values of `table.values()`, or `None` when the row is not there.
    pub(crate) values: Option<Vec<Value>>,
}

/// A row that changed since the devices last agreed on it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Change {
    /// The row now.
    pub(crate) row: Row,
    /// The values that the devices last agreed on, or `None` when the other devices do not have the row.
    pub(crate) agreed: Option<Vec<Value>>,
    /// The time of the last change on this device, in milliseconds of its clock.
    pub(crate) at: i64,
}

/// Up to `limit` rows that this device did not send, in the order of `TABLES`. A batch has all the unsent
/// rows of a table that refers to itself, or none, in the order of `order::changes`. Thus a send can stop
/// between any two pages, and a page never comes before the page that it is in. The caller has a write
/// transaction.
pub(crate) fn unsent(db: &Connection, limit: usize) -> rusqlite::Result<Vec<Change>> {
    let mut changes = Vec::new();
    for table in TABLES {
        if table.refers_to_itself {
            let start = changes.len();
            read_unsent(db, table, limit, &mut changes)?;
            let tree = changes.split_off(start);
            let mut depths = HashMap::new();
            changes.extend(order::changes(tree, |key| {
                depth(db, table, key, &mut depths)
            })?);
        } else if !read_unsent(db, table, limit, &mut changes)? {
            break;
        }
    }
    Ok(changes)
}

/// All the rows that this device did not send, in no order. A merge needs no order, and the order of the
/// pages costs a read of their parents.
pub(crate) fn all_unsent(db: &Connection) -> rusqlite::Result<Vec<Change>> {
    let mut changes = Vec::new();
    for table in TABLES {
        read_unsent(db, table, usize::MAX, &mut changes)?;
    }
    Ok(changes)
}

/// The depth of the row `key` of `table`, which refers to itself: 0 for a row with no parent, and one more
/// than its parent for another row. A row that is not there has the depth 0, and a row in a loop a large
/// depth. `known` keeps the depths that it read, thus rows with the same parents read them once.
fn depth(
    db: &Connection,
    table: &Table,
    key: &str,
    known: &mut HashMap<String, u32>,
) -> rusqlite::Result<u32> {
    let mut parent = db.prepare_cached(&format!(
        "SELECT hex(parent_id) FROM {} WHERE {} = unhex(?1) AND parent_id IS NOT NULL",
        table.name, table.key[0]
    ))?;
    let (mut path, mut key) = (Vec::new(), key.to_owned());
    // The depth of the row above the path, or `None` when the last row of the path has no parent.
    let mut depth = loop {
        if let Some(&depth) = known.get(&key) {
            break Some(depth);
        }
        // A tree deeper than this is a loop.
        if path.len() == 100_000 {
            return Ok(u32::MAX);
        }
        let up: Option<String> = parent.query_row([&key], |row| row.get(0)).optional()?;
        path.push(key);
        match up {
            Some(up) => key = up,
            None => break None,
        }
    };
    for key in path.into_iter().rev() {
        let below = depth.map_or(0, |depth: u32| depth.saturating_add(1));
        known.insert(key, below);
        depth = Some(below);
    }
    Ok(depth.expect("a depth for the row or the path"))
}

/// Adds the unsent rows of `table` to `changes`, up to `limit` in all, or all of them when the table refers
/// to itself. It returns false when `changes` is full.
fn read_unsent(
    db: &Connection,
    table: &'static Table,
    limit: usize,
    changes: &mut Vec<Change>,
) -> rusqlite::Result<bool> {
    // The last key that a read of the table gave.
    let mut last = String::new();
    loop {
        let room = limit.saturating_sub(changes.len());
        if room == 0 && !table.refers_to_itself {
            return Ok(false);
        }
        // A negative limit is no limit in SQLite.
        let room = if table.refers_to_itself {
            -1
        } else {
            i64::try_from(room).unwrap_or(-1)
        };
        let values = all(table.values(), "t.{c}", ", ");
        let mut rows = db.prepare_cached(&format!(
            "SELECT r.key, r.existed, r.changed_at, t.{} IS NOT NULL, {values} \
             FROM sync_row AS r LEFT JOIN {} AS t ON {} \
             WHERE r.kind = ?1 AND r.key > ?3 ORDER BY r.key LIMIT ?2",
            table.key[0],
            table.name,
            by_key(table, "t.", "r.key")
        ))?;
        let marked = rows
            .query_map((table.name, room, &last), |row| {
                let present: bool = row.get(3)?;
                let values = (0..table.values().len())
                    .map(|index| row.get(4 + index))
                    .collect::<rusqlite::Result<Vec<Value>>>()?;
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    present.then_some(values),
                ))
            })?
            .collect::<rusqlite::Result<Vec<(String, bool, i64, _)>>>()?;
        let mut forgot = false;
        if let Some((key, ..)) = marked.last() {
            last.clone_from(key);
        }
        for (key, existed, at, values) in marked {
            let agreed = match existed {
                true => Some(agreed(db, table, &key, values.as_deref())?),
                false => None,
            };
            // A removal of a picture does not sync, also when it came during a send.
            if agreed == values || (values.is_none() && !table.removals_sync) {
                forget(db, table, &key)?;
                forgot = true;
                continue;
            }
            let row = Row { table, key, values };
            changes.push(Change { row, agreed, at });
        }
        // A forgotten row took room in the batch. A new read finds the rows after it.
        if !forgot || table.refers_to_itself {
            break;
        }
    }
    Ok(true)
}

/// Gives each row of `table` to `each`, as all the devices have it after the last entry that this device took:
/// a row with no unsent change as it is, and a changed or removed row at its agreed version. A new row of
/// this device is not there. A picture that this device removed is also not there, and a block that uses it
/// gets it from the storage. It reads only.
pub(crate) fn agreed_rows<E: From<rusqlite::Error>>(
    db: &Connection,
    table: &'static Table,
    mut each: impl FnMut(Row) -> Result<(), E>,
) -> Result<(), E> {
    let key = super::marks::key(table, Some("t"));
    let mut rows = db.prepare(&format!(
        "SELECT {key}, {} FROM {} AS t WHERE NOT EXISTS \
         (SELECT 1 FROM sync_row WHERE kind = ?1 AND key = {key})",
        all(table.values(), "t.{c}", ", "),
        table.name
    ))?;
    let mut rows = rows.query([table.name])?;
    while let Some(row) = rows.next()? {
        let values = (0..table.values().len())
            .map(|index| row.get(1 + index))
            .collect::<rusqlite::Result<Vec<Value>>>()?;
        let key = row.get(0)?;
        each(Row {
            table,
            key,
            values: Some(values),
        })?;
    }
    let mut marked = db.prepare_cached("SELECT key FROM sync_row WHERE kind = ?1 AND existed")?;
    let mut marked = marked.query([table.name])?;
    while let Some(row) = marked.next()? {
        let key: String = row.get(0)?;
        let now = now(db, table, &key)?;
        // A removal that does not sync keeps no agreed values.
        if now.is_none() && !table.removals_sync {
            continue;
        }
        let values = Some(agreed(db, table, &key, now.as_deref())?);
        each(Row { table, key, values })?;
    }
    Ok(())
}

/// Whether this device has rows that it did not send. It reads only, thus it needs no write transaction.
pub(crate) fn any_unsent(db: &Connection) -> rusqlite::Result<bool> {
    db.prepare_cached("SELECT EXISTS (SELECT 1 FROM sync_row)")?
        .query_row([], |row| row.get(0))
}

/// The unsent change of this device to the row `key` of `table`, or `None` when the row is at its agreed
/// version.
pub(crate) fn change(
    db: &Connection,
    table: &'static Table,
    key: &str,
) -> rusqlite::Result<Option<Change>> {
    let found: Option<(bool, i64)> = db
        .prepare_cached("SELECT existed, changed_at FROM sync_row WHERE kind = ?1 AND key = ?2")?
        .query_row((table.name, key), |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((existed, at)) = found else {
        return Ok(None);
    };
    let values = now(db, table, key)?;
    let agreed = match existed {
        true => Some(agreed(db, table, key, values.as_deref())?),
        false => None,
    };
    let row = Row {
        table,
        key: key.to_owned(),
        values,
    };
    Ok((agreed != row.values).then_some(Change { row, agreed, at }))
}

/// Makes the versions in `rows` the versions that the other devices have. A row that did not change
/// since then needs no send. A row that changed stays unsent, with the new agreed version.
pub(crate) fn mark_agreed(db: &Connection, rows: &[Row]) -> rusqlite::Result<()> {
    for row in rows {
        let now = now(db, row.table, &row.key)?;
        if now == row.values {
            forget(db, row.table, &row.key)?;
            continue;
        }
        let (kind, key) = (row.table.name, &row.key);
        db.prepare_cached(
            "INSERT INTO sync_row (kind, key, existed) VALUES (?1, ?2, ?3) \
             ON CONFLICT (kind, key) DO UPDATE SET existed = excluded.existed",
        )?
        .execute((kind, key, row.values.is_some()))?;
        db.prepare_cached("DELETE FROM sync_cell WHERE kind = ?1 AND key = ?2")?
            .execute((kind, key))?;
        let Some(values) = &row.values else {
            continue;
        };
        let mut keep = db.prepare_cached(
            "INSERT INTO sync_cell (kind, key, name, value) VALUES (?1, ?2, ?3, ?4)",
        )?;
        for (index, (name, value)) in row.table.values().iter().zip(values).enumerate() {
            if now.as_ref().is_none_or(|now| now[index] != *value) {
                keep.execute((kind, key, name, value))?;
            }
        }
    }
    Ok(())
}

/// Writes `rows`, which come from another device, and makes them agreed, thus this device does not send
/// them back. A row refers only to rows of `rows`, or to rows that are there. The other columns of a row
/// that is there keep their values. An unsent change of this device to one of the rows goes, thus the caller
/// merges such changes into `rows` first.
pub(crate) fn apply(db: &Connection, rows: &[Row]) -> rusqlite::Result<()> {
    put(db, rows)?;
    mark_agreed(db, rows)
}

/// Writes `rows` as `apply` does, but as changes of this device: the triggers mark them, and they wait for
/// the next send.
pub(crate) fn put(db: &Connection, rows: &[Row]) -> rusqlite::Result<()> {
    // A page can come before the page that it is in. The check of the references waits for the commit.
    db.pragma_update(None, "defer_foreign_keys", true)?;
    for row in rows {
        write(db, row)?;
    }
    for row in rows {
        place(db, row)?;
    }
    Ok(())
}

/// Writes the row `row`. A row of a table with order keys that are unique in a parent gets a key that no
/// other row has, and `place` gives it its own key after all the rows are written.
fn write(db: &Connection, row: &Row) -> rusqlite::Result<()> {
    let table = row.table;
    let Some(values) = &row.values else {
        let sql = format!(
            "DELETE FROM {} WHERE {}",
            table.name,
            by_key(table, "", "?1")
        );
        db.prepare_cached(&sql)?.execute([&row.key])?;
        return Ok(());
    };
    // A row that is there with these values needs no write. An update copies the whole row, such as the
    // bytes of a picture that the receive got before the entry. A row with an order key in a parent gets
    // its own key in `place`, thus it is written.
    if table.order_in.is_none() && now(db, table, &row.key)?.as_ref() == Some(values) {
        return Ok(());
    }
    let keys = all(table.key, "{c}", ", ");
    let numbers =
        (0..table.key.len()).map(|index| format!("unhex(substr(?1, {}, 32))", 1 + 32 * index));
    let numbers = numbers.chain((0..values.len()).map(|index| format!("?{}", index + 2)));
    let set = table.values().iter().enumerate();
    let set = set.map(|(index, column)| format!("{column} = ?{}", index + 2));
    // An update, and an insert when no row changed, and no upsert: a conflict clause of the statement takes
    // the place of the `OR IGNORE` of the triggers of the search words.
    let update = format!(
        "UPDATE {} SET {} WHERE {}",
        table.name,
        set.collect::<Vec<_>>().join(", "),
        by_key(table, "", "?1")
    );
    let insert = format!(
        "INSERT INTO {} ({keys}, {}) VALUES ({})",
        table.name,
        table.values().join(", "),
        numbers.collect::<Vec<_>>().join(", ")
    );
    let mut values = values.clone();
    if table.order_in.is_some() {
        // The hexadecimal order keys sort before "z", and each key of a row is different.
        values[column(table, "order_key")] = Value::Text(format!("z{}", row.key));
    }
    let params: Vec<Value> = std::iter::once(Value::Text(row.key.clone()))
        .chain(values)
        .collect();
    if db
        .prepare_cached(&update)?
        .execute(params_from_iter(&params))?
        == 0
    {
        db.prepare_cached(&insert)?
            .execute(params_from_iter(&params))?;
    }
    Ok(())
}

/// Gives the written row `row` its own order key. A row of this device that has the key moves just after
/// it, and waits for the next send. Two devices can give one key to two different rows, such as after an
/// Enter after the same block, and a batch can bring the new keys of only some rows of a page.
fn place(db: &Connection, row: &Row) -> rusqlite::Result<()> {
    let (table, Some(parent), Some(values)) = (row.table, row.table.order_in, &row.values) else {
        return Ok(());
    };
    let (parent_id, key) = (
        &values[column(table, parent)],
        &values[column(table, "order_key")],
    );
    let holder: Option<i64> = db
        .prepare_cached(&format!(
            "SELECT rowid FROM {} WHERE {parent} = ?1 AND order_key = ?2",
            table.name
        ))?
        .query_row((parent_id, key), |row| row.get(0))
        .optional()?;
    if let (Some(holder), Value::Text(key)) = (holder, key) {
        let next: Option<String> = db
            .prepare_cached(&format!(
                "SELECT min(order_key) FROM {} WHERE {parent} = ?1 AND order_key > ?2 \
                 AND order_key NOT GLOB 'z*'",
                table.name
            ))?
            .query_row((parent_id, key), |row| row.get(0))?;
        let new = key_between(key, next.as_deref(), 1);
        db.prepare_cached(&format!(
            "UPDATE {} SET order_key = ?2 WHERE rowid = ?1",
            table.name
        ))?
        .execute((holder, new))?;
    }
    let sql = format!(
        "UPDATE {} SET order_key = ?2 WHERE {}",
        table.name,
        by_key(table, "", "?1")
    );
    db.prepare_cached(&sql)?.execute((&row.key, key))?;
    Ok(())
}

/// The place of the column `name` in the values of `table`. The lists are constants.
pub(crate) fn column(table: &Table, name: &str) -> usize {
    table
        .values()
        .iter()
        .position(|column| *column == name)
        .expect("a column of the list")
}

/// The agreed values of the marked row `key`, whose values are `now`. A column with no kept value did
/// not change since then.
fn agreed(
    db: &Connection,
    table: &Table,
    key: &str,
    now: Option<&[Value]>,
) -> rusqlite::Result<Vec<Value>> {
    let mut agreed = now.map_or_else(|| vec![Value::Null; table.values().len()], <[_]>::to_vec);
    let mut cells =
        db.prepare_cached("SELECT name, value FROM sync_cell WHERE kind = ?1 AND key = ?2")?;
    let mut cells = cells.query((table.name, key))?;
    while let Some(cell) = cells.next()? {
        let name: String = cell.get(0)?;
        if let Some(index) = table.values().iter().position(|column| *column == name) {
            agreed[index] = cell.get(1)?;
        }
    }
    Ok(agreed)
}

/// The values of the row `key` now, or `None` when it is not there.
pub(crate) fn now(
    db: &Connection,
    table: &Table,
    key: &str,
) -> rusqlite::Result<Option<Vec<Value>>> {
    let sql = format!(
        "SELECT {} FROM {} WHERE {}",
        table.values().join(", "),
        table.name,
        by_key(table, "", "?1")
    );
    db.prepare_cached(&sql)?
        .query_row([key], |row| {
            (0..table.values().len())
                .map(|index| row.get(index))
                .collect()
        })
        .optional()
}

/// Removes the mark of the row `key`, and its agreed values.
fn forget(db: &Connection, table: &Table, key: &str) -> rusqlite::Result<()> {
    db.prepare_cached("DELETE FROM sync_row WHERE kind = ?1 AND key = ?2")?
        .execute((table.name, key))?;
    Ok(())
}

/// The hexadecimal digits of `bytes`, as `hex()` of SQLite gives them.
pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut text = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    text
}

/// The SQL test that the key columns of a row, each with `prefix`, are the key in the SQL `hex`. Each id
/// is 32 digits.
fn by_key(table: &Table, prefix: &str, hex: &str) -> String {
    let tests = table.key.iter().enumerate().map(|(index, column)| {
        format!(
            "{prefix}{column} = unhex(substr({hex}, {}, 32))",
            1 + 32 * index
        )
    });
    tests.collect::<Vec<_>>().join(" AND ")
}
