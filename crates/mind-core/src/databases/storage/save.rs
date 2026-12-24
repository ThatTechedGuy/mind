//! What: This file is responsible for the save of the changes to a database.
//! Why: the file must have the same content as the memory of the app after each change, also after
//! Undo. The lists of recent pages need the time of the change.
//! How: each `Change` is one statement, and they run in their order. A change of values is a change of
//! the rows, and a change of the fields or the choices is a change of the database page. A change of a
//! view changes no time, because it only shows the rows in another way.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use rusqlite::{Connection, OptionalExtension as _};

use super::values::{from_sql, to_sql};
use crate::{
    PageId, Result,
    databases::{Change, FieldKind},
    pages::service::{now, write_title},
};

/// Writes `changes` to the database `id`, and the time of the change to the pages that changed. The
/// caller has the transaction.
pub(in crate::databases) fn save(
    db: &Connection,
    id: PageId,
    changes: &[Change],
) -> rusqlite::Result<()> {
    write(db, id, changes)?;
    // A field that goes, or gets another type, changes the values of all the rows. Then only the
    // database is new, or the rows fill the lists of recent pages.
    let fields = |change: &Change| matches!(change, Change::Field(..));
    let edited: HashSet<PageId> = match changes.iter().any(fields) {
        true => HashSet::from([id]),
        false => changes
            .iter()
            .filter_map(|change| match change {
                Change::Value(row, ..) => Some(*row),
                Change::Choice(..) => Some(id),
                Change::Field(..) | Change::View(..) => None,
            })
            .collect(),
    };
    let now = now();
    let mut edit = db.prepare_cached("UPDATE page SET edited_at = ?2 WHERE id = ?1")?;
    for page in edited {
        edit.execute((page.0, now))?;
    }
    Ok(())
}

/// Writes `changes` to the database `id`, and the new titles of the rows. The caller has the transaction.
pub(in crate::databases) fn save_with_titles(
    db: &Connection,
    id: PageId,
    changes: &[Change],
    titles: &[(PageId, String)],
    author: Option<&str>,
) -> Result<()> {
    save(db, id, changes)?;
    for (row, title) in titles {
        write_title(db, *row, title, author)?;
    }
    Ok(())
}

/// Whether each new value of `changes` fits the type that its field has now. The views do not show another
/// one.
pub(in crate::databases) fn values_fit(
    db: &Connection,
    changes: &[Change],
) -> rusqlite::Result<bool> {
    let mut query =
        db.prepare_cached("SELECT kind, target_id FROM database_field WHERE id = ?1")?;
    let mut kinds = HashMap::new();
    for change in changes {
        let Change::Value(_, field, Some(value)) = change else {
            continue;
        };
        let kind = match kinds.entry(*field) {
            Entry::Occupied(kind) => *kind.get(),
            Entry::Vacant(entry) => *entry.insert(
                query
                    .query_row([field.0], |row| {
                        let target = row.get::<_, Option<_>>(1)?.map(PageId);
                        Ok(FieldKind::from_code(row.get(0)?, target))
                    })
                    .optional()?
                    .flatten(),
            ),
        };
        let is_shown = |kind| from_sql(kind, (&to_sql(value)).into()).is_some();
        if !kind.is_none_or(is_shown) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes `changes` to the database `id`. The caller has the transaction.
pub(in crate::databases) fn write(
    db: &Connection,
    id: PageId,
    changes: &[Change],
) -> rusqlite::Result<()> {
    for change in changes {
        match change {
            // An upsert and not `INSERT OR REPLACE`, which removes the old row, and then the values
            // of the field go with it.
            Change::Field(field, Some(new)) => db
                .prepare_cached(
                    "INSERT INTO database_field (id, database_id, name, kind, target_id, order_key) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                     ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind, \
                     target_id = excluded.target_id, order_key = excluded.order_key",
                )?
                .execute((
                    field.0,
                    id.0,
                    &new.name,
                    new.kind.code(),
                    new.kind.target().map(|target| target.0),
                    &new.order_key,
                ))?,
            Change::Field(field, None) => db
                .prepare_cached("DELETE FROM database_field WHERE id = ?1")?
                .execute([field.0])?,
            Change::Choice(choice, Some(new)) => db
                .prepare_cached(
                    "INSERT INTO database_choice (id, field_id, name, colour, order_key) \
                     VALUES (?1, ?2, ?3, ?4, ?5) \
                     ON CONFLICT (id) DO UPDATE SET name = excluded.name, \
                     colour = excluded.colour, order_key = excluded.order_key",
                )?
                .execute((
                    choice.0,
                    new.field.0,
                    &new.name,
                    new.colour.code(),
                    &new.order_key,
                ))?,
            Change::Choice(choice, None) => db
                .prepare_cached("DELETE FROM database_choice WHERE id = ?1")?
                .execute([choice.0])?,
            Change::View(view, Some(new)) => {
                let settings = serde_json::to_string(&new.settings)
                    .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
                db.prepare_cached(
                    "INSERT INTO database_view \
                     (id, database_id, name, layout, settings, order_key) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                     ON CONFLICT (id) DO UPDATE SET name = excluded.name, \
                     layout = excluded.layout, settings = excluded.settings, \
                     order_key = excluded.order_key",
                )?
                .execute((
                    view.0,
                    id.0,
                    &new.name,
                    new.layout.code(),
                    settings,
                    &new.order_key,
                ))?
            }
            Change::View(view, None) => db
                .prepare_cached("DELETE FROM database_view WHERE id = ?1")?
                .execute([view.0])?,
            // A row that was deleted for good keeps its values in the memory of the app, and Undo of
            // the removal of a field gives them back. There is no page for them, thus they stay out.
            Change::Value(row, field, Some(new)) => db
                .prepare_cached(
                    "INSERT INTO field_value (field_id, page_id, value) \
                     SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM page WHERE id = ?2) \
                     ON CONFLICT (field_id, page_id) DO UPDATE SET value = excluded.value",
                )?
                .execute((field.0, row.0, to_sql(new)))?,
            Change::Value(row, field, None) => db
                .prepare_cached("DELETE FROM field_value WHERE field_id = ?1 AND page_id = ?2")?
                .execute((field.0, row.0))?,
        };
    }
    Ok(())
}
