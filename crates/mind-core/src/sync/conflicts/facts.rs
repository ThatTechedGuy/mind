//! What: This file is responsible for what a change that met is now. It finds the page and its title, tells
//! whether the page is in the Trash and whether the line is still there, and finds the name of the row. It
//! also gives the value that lost in the words of the user, such as the title of a page in place of its id.
//! Why: the list shows a change long after the merge. The page or the line can be gone, the page can have a
//! new title, and an old version can leave the history. The list must tell the truth of now, and must not
//! offer a way to something that is gone.
//! How: a few small reads for each item, when the list loads. The key of a row is in hexadecimal digits, 32
//! for each id, thus `unhex` of SQLite gives the id back. The list is short, thus this costs little.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, types::Value};
use uuid::Uuid;

use super::{Conflict, Facts, Other, text};
use crate::{
    PageId,
    databases::{FieldKind, from_sql, value_words},
};

/// The id of the first row, in the hexadecimal digits of a key.
const FIRST_ID: &str = "unhex(substr(?1, 1, 32))";

/// Gives `conflict` its page, title, Trash, line, and version as they are now, and returns the facts for its
/// words. `key` is the key of its row, and `other` the value that lost, as the merge kept it.
pub(super) fn find(
    db: &Connection,
    conflict: &mut Conflict,
    key: &str,
    other: Value,
) -> rusqlite::Result<Facts> {
    // A line can move to another page. Its page now is the place to show.
    if let Some(block) = conflict.block {
        let sql = "SELECT page_id FROM block WHERE id = ?1";
        let page = one::<Uuid>(db, sql, block.uuid())?;
        conflict.line_here = page.is_some();
        conflict.page = page.map(PageId).or(conflict.page);
    }
    if conflict.page.is_none() && conflict.table == "database_choice" {
        let sql = "SELECT database_id FROM database_choice JOIN database_field \
                   ON database_field.id = field_id WHERE database_choice.id = unhex(?1)";
        conflict.page = one::<Uuid>(db, sql, key)?.map(PageId);
    }
    if let Some(page) = conflict.page {
        let sql = "SELECT title, trashed_at IS NOT NULL FROM page WHERE id = ?1";
        let found = db
            .prepare_cached(sql)?
            .query_row([page.0], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        (conflict.title, conflict.trashed) =
            found.map_or((None, false), |(title, trashed)| (Some(title), trashed));
    }
    if let Some(version) = conflict.version {
        let sql = "SELECT 1 FROM page_version WHERE id = ?1";
        let kept = one::<i64>(db, sql, version.0)?.is_some();
        // The history of a page in the Trash does not open.
        let opens = conflict.title.is_some() && !conflict.trashed;
        conflict.version = conflict.version.filter(|_| kept && opens);
    }
    Ok(Facts {
        name: name(db, &conflict.table, key)?,
        other: readable(db, conflict, key, other)?,
    })
}

/// The name of the row `key` of `table` now, or of its field for a value of a database.
fn name(db: &Connection, table: &str, key: &str) -> rusqlite::Result<Option<String>> {
    let table = match table {
        "database_field" | "field_value" => "database_field",
        "database_view" => "database_view",
        "database_choice" => "database_choice",
        "person" => "person",
        _ => return Ok(None),
    };
    one(
        db,
        &format!("SELECT name FROM {table} WHERE id = {FIRST_ID}"),
        key,
    )
}

/// The value `other` that lost, in the words of the user.
fn readable(
    db: &Connection,
    conflict: &Conflict,
    key: &str,
    other: Value,
) -> rusqlite::Result<Other> {
    let page_title = |id: &[u8]| -> rusqlite::Result<Other> {
        let title = one::<String>(db, "SELECT title FROM page WHERE id = ?1", id)?;
        Ok(title.map_or(Other::Gone, Other::Text))
    };
    match (conflict.table.as_str(), conflict.column.as_deref(), &other) {
        (_, _, Value::Null) => Ok(Other::Empty),
        ("page", Some("parent_id"), Value::Blob(id)) => page_title(id),
        ("database_field", Some("kind"), Value::Integer(code)) => {
            let kind = u8::try_from(*code).ok().and_then(|code| {
                // A link to pages needs a database, but its name does not.
                FieldKind::from_code(code, Some(PageId(Uuid::nil())))
            });
            Ok(kind.map_or(Other::Empty, |kind| Other::Text(kind.name().to_owned())))
        }
        ("field_value", _, _) => value_text(db, key, other),
        _ => Ok(text(other).map_or(Other::Empty, Other::Text)),
    }
}

/// The value `value` of the field in the key `key`, as the table shows it: a text, a number, a day, "Yes",
/// or the names of choices or the titles of pages.
fn value_text(db: &Connection, key: &str, value: Value) -> rusqlite::Result<Other> {
    let sql = format!("SELECT kind, target_id FROM database_field WHERE id = {FIRST_ID}");
    let field = db
        .prepare_cached(&sql)?
        .query_row([key], |row| {
            Ok((row.get::<_, u8>(0)?, row.get::<_, Option<Uuid>>(1)?))
        })
        .optional()?;
    let kind = field.and_then(|(code, target)| FieldKind::from_code(code, target.map(PageId)));
    let Some(value) = kind.and_then(|kind| from_sql(kind, (&value).into())) else {
        // The field is gone or has another type. Only a text still reads as the user wrote it.
        return Ok(match value {
            Value::Text(text) => Other::Text(text),
            _ => Other::Gone,
        });
    };
    // The names of the choices and the titles of the pages of the value, by id.
    let mut names = HashMap::new();
    let (sql, ids): (_, Vec<Uuid>) = match &value {
        crate::Value::Choices(ids) => (
            "SELECT name FROM database_choice WHERE id = ?1",
            ids.iter().map(|&id| id.into()).collect(),
        ),
        crate::Value::Pages(ids) => (
            "SELECT title FROM page WHERE id = ?1",
            ids.iter().map(|id| id.0).collect(),
        ),
        _ => ("", Vec::new()),
    };
    for id in ids {
        if let Some(name) = one::<String>(db, sql, id)? {
            names.insert(id, name);
        }
    }
    let name = |id: Uuid| names.get(&id).map(String::as_str);
    let text = value_words(&value, |id| name(id.into()), |id| name(id.0));
    // The choices or the pages of the value are all gone.
    Ok(match text.is_empty() {
        true => Other::Gone,
        false => Other::Text(text),
    })
}

/// The first column of the one row of `sql` with the parameter `param`, if any.
fn one<T: rusqlite::types::FromSql>(
    db: &Connection,
    sql: &str,
    param: impl rusqlite::ToSql,
) -> rusqlite::Result<Option<T>> {
    db.prepare_cached(sql)?
        .query_row([param], |row| row.get(0))
        .optional()
}
