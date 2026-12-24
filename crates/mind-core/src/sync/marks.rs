//! What: This file is responsible for the marks of the rows that sync did not send yet. It turns sync
//! on and off, and keeps the triggers of the file the same as the list of `tables.rs`.
//! Why: the services, the `mind` program, the assistants, and each call with SQL of its own write the
//! rows. A trigger in the file sees each of these writes, in the same transaction, thus no change is
//! lost. With sync off, the triggers are not there, thus a save costs nothing more.
//! How: for each table that syncs, a trigger after an insert, an update, and a removal writes the key of
//! the row to `sync_row`, and the agreed value of each changed column to `sync_cell`. A row or a value that
//! has a mark keeps it, thus the agreed version stays until sync sends the row. Each change also writes its
//! time, for the merge of two changes to one value. A column that
//! is not in the list, such as the time of the last open, starts no trigger. An `INSERT OR REPLACE` runs
//! the triggers of the removal only on a connection with `recursive_triggers`, which each connection of
//! Mind has. shortcut: a REPLACE from a program outside Mind loses the agreed version; add a trigger
//! before each insert if such a program must write.

use rusqlite::{Connection, TransactionBehavior};

use super::tables::{TABLES, Table};
use crate::Result;

/// The name of one trigger that is there exactly when sync is on.
const ON_TRIGGER: &str = "sync_page_insert";

/// Whether sync is on.
pub(crate) fn is_on(db: &Connection) -> rusqlite::Result<bool> {
    db.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'trigger' AND name = ?1)",
    )?
    .query_row([ON_TRIGGER], |row| row.get(0))
}

/// Turns sync on, and marks each row that is there as new. The device gets a new id, and starts at the
/// first entry of the log. The caller has the transaction.
pub(crate) fn turn_on(db: &Connection) -> rusqlite::Result<()> {
    if is_on(db)? {
        return Ok(());
    }
    // Another program can have left some of the triggers.
    drop_triggers(db)?;
    db.execute_batch(
        "DELETE FROM sync_row; DELETE FROM sync_log; \
         INSERT INTO sync_log (device) VALUES (randomblob(16));",
    )?;
    for trigger in triggers() {
        db.execute(&trigger, [])?;
    }
    for table in TABLES {
        db.execute(
            &format!(
                "INSERT INTO sync_row (kind, key, existed) SELECT '{}', {}, 0 FROM {0}",
                table.name,
                key(table, None)
            ),
            [],
        )?;
    }
    Ok(())
}

/// Turns sync off, and forgets the marks and the place in the log. The caller has the transaction.
pub(crate) fn turn_off(db: &Connection) -> rusqlite::Result<()> {
    drop_triggers(db)?;
    db.execute_batch("DELETE FROM sync_row; DELETE FROM sync_log;")?;
    Ok(())
}

/// Gives the file the triggers of this version of Mind when sync is on, because an older version can
/// have marked other columns.
pub(crate) fn refresh(db: &mut Connection) -> Result<()> {
    if !is_on(db)? {
        return Ok(());
    }
    let mut wanted = triggers();
    wanted.sort();
    let mut found: Vec<String> = db
        .prepare("SELECT sql FROM sqlite_schema WHERE type = 'trigger' AND name GLOB 'sync_*'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    found.sort();
    if found == wanted {
        return Ok(());
    }
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    drop_triggers(&transaction)?;
    for trigger in wanted {
        transaction.execute(&trigger, [])?;
    }
    transaction.commit()?;
    Ok(())
}

/// Removes the triggers of sync from the file.
fn drop_triggers(db: &Connection) -> rusqlite::Result<()> {
    let names: Vec<String> = db
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'trigger' AND name GLOB 'sync_*'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for name in names {
        db.execute(&format!("DROP TRIGGER {name}"), [])?;
    }
    Ok(())
}

/// The SQL of the triggers, one statement for each trigger.
fn triggers() -> Vec<String> {
    let mut sql = Vec::new();
    for table in TABLES {
        let name = table.name;
        let (new, old) = (key(table, Some("new")), key(table, Some("old")));
        let inserted = mark(name, &new, 0, "");
        // A removed row keeps all of its agreed values, thus it can come back as it was.
        let removed = match table.removals_sync {
            true => format!("{} {}", mark(name, &old, 1, ""), agreed(table, &old, false)),
            false => String::new(),
        };
        let same_key = all(table.key, "old.{c} IS new.{c}", " AND ");
        let changed = all(table.values(), &differs("{c}"), " OR ");
        let timed = table.values().iter().copied();
        let timed: Vec<&str> = timed.filter(|c| !NO_TIME.contains(&(name, *c))).collect();
        let when = match timed.len() == table.values().len() {
            true => String::new(),
            false => format!(" AND ({})", all(&timed, &differs("{c}"), " OR ")),
        };
        sql.push(format!(
            "CREATE TRIGGER sync_{name}_insert AFTER INSERT ON {name} BEGIN {inserted} END"
        ));
        sql.push(format!(
            "CREATE TRIGGER sync_{name}_update AFTER UPDATE OF {} ON {name} \
             WHEN {same_key} AND ({changed}) BEGIN {} {} END",
            table.values().join(", "),
            mark(name, &old, 1, &when),
            agreed(table, &old, true)
        ));
        // A new key is a new row, and the row of the old key goes.
        sql.push(format!(
            "CREATE TRIGGER sync_{name}_rekey AFTER UPDATE OF {} ON {name} \
             WHEN NOT ({same_key}) BEGIN {removed} {inserted} END",
            table.key.join(", ")
        ));
        if table.removals_sync {
            sql.push(format!(
                "CREATE TRIGGER sync_{name}_delete AFTER DELETE ON {name} BEGIN {removed} END"
            ));
        }
    }
    sql
}

/// The SQL that marks the row with the key `key` of the table `table`, unless it has a mark, and keeps the
/// time of the change when the SQL test `when`, which starts with " AND", is true. A conflict clause such as
/// `OR IGNORE` would not do: SQLite takes the clause of the statement that started the trigger, such as an
/// upsert, in its place.
fn mark(table: &str, key: &str, existed: u8, when: &str) -> String {
    format!(
        "INSERT INTO sync_row (kind, key, existed) SELECT '{table}', {key}, {existed} \
         WHERE NOT EXISTS (SELECT 1 FROM sync_row WHERE kind = '{table}' AND key = {key}); \
         UPDATE sync_row SET changed_at = {NOW} WHERE kind = '{table}' AND key = {key}{when};"
    )
}

/// The columns whose change keeps the time of the last change of the row: each save of a text writes the
/// time of the edit of its page, and an old new title must not become new with it. shortcut: a row has one
/// time, thus a title and an icon that changed at different times both have the later time; keep a time for
/// each value if users see an old value win.
const NO_TIME: &[(&str, &str)] = &[("page", "edited_at")];

/// The SQL of the time now, in milliseconds since 1970, as `pages::service::now` gives it.
const NOW: &str = "CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)";

/// The SQL that keeps the agreed values of the old row with the key `key`: the values that changed, or
/// all of them. A new row has no agreed values, and a value that is kept stays.
fn agreed(table: &Table, key: &str, only_changed: bool) -> String {
    let test = match only_changed {
        true => format!(" WHERE {}", differs("{c}")),
        false => String::new(),
    };
    let cells = all(
        table.values(),
        &format!("SELECT '{{c}}' AS name, old.{{c}} AS value{test}"),
        " UNION ALL ",
    );
    format!(
        "INSERT INTO sync_cell (kind, key, name, value) \
         SELECT '{0}', {key}, name, value FROM ({cells}) AS cell \
         WHERE (SELECT existed FROM sync_row WHERE kind = '{0}' AND key = {key}) \
         AND NOT EXISTS (SELECT 1 FROM sync_cell \
             WHERE kind = '{0}' AND key = {key} AND name = cell.name);",
        table.name
    )
}

/// The test that the column `column` changed. A column of the type `ANY` can keep the value and change
/// its type, such as 1 to 1.0, which `IS NOT` does not see.
fn differs(column: &str) -> String {
    format!("(old.{column} IS NOT new.{column} OR typeof(old.{column}) <> typeof(new.{column}))")
}

/// The SQL of the key of a row: the hexadecimal digits of its key columns, of `row` in a trigger, or of
/// the table in a query.
pub(super) fn key(table: &Table, row: Option<&str>) -> String {
    let prefix = row.map(|row| format!("{row}.")).unwrap_or_default();
    all(table.key, &format!("hex({prefix}{{c}})"), " || ")
}

/// `pattern` for each of `columns`, with `{c}` as the column, joined with `separator`.
pub(super) fn all(columns: &[&str], pattern: &str, separator: &str) -> String {
    let parts = columns.iter().map(|column| pattern.replace("{c}", column));
    parts.collect::<Vec<_>>().join(separator)
}
