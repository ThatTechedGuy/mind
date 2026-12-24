//! What: This file is responsible for the load of a database. It reads the fields, the choices, the
//! views, and the values.
//! Why: a view filters and sorts all the rows, thus an app needs all the values in the memory. It must
//! have them fast, also with 10,000 rows.
//! How: one query for each table. The key of `field_value` starts with the field, thus the values come
//! from one part of the file for each field. A field or a layout with a code that is not known, such as
//! in a damaged file, does not stop the load: the field does not show, and the view is a table. A
//! database with no view gets a table. The titles and the order of the rows are in the `PageTree`.

use std::collections::HashMap;

use mind_editor::Colour;
use rusqlite::Connection;

use super::values::from_sql;
use crate::{
    Error, PageId, Result,
    databases::{
        Choice, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Layout, Value, View, ViewId,
        rules::new_view,
    },
};

/// Reads the content of the database `id`. A page that is not a database has no fields.
pub(in crate::databases) fn load(db: &Connection, id: PageId) -> rusqlite::Result<DatabaseContent> {
    let fields: Vec<Option<Field>> = db
        .prepare_cached(
            "SELECT id, name, kind, target_id, order_key FROM database_field \
             WHERE database_id = ?1 ORDER BY order_key, id",
        )?
        .query_map([id.0], |row| {
            let target = row.get::<_, Option<_>>(3)?.map(PageId);
            FieldKind::from_code(row.get(2)?, target)
                .map(|kind| {
                    Ok(Field {
                        id: FieldId(row.get(0)?),
                        name: row.get(1)?,
                        kind,
                        order_key: row.get(4)?,
                    })
                })
                .transpose()
        })?
        .collect::<rusqlite::Result<_>>()?;
    let fields: Vec<Field> = fields.into_iter().flatten().collect();

    let choices = db
        .prepare_cached(
            "SELECT id, field_id, name, colour, order_key FROM database_choice \
             WHERE field_id IN (SELECT id FROM database_field WHERE database_id = ?1)",
        )?
        .query_map([id.0], |row| {
            let id = ChoiceId(row.get(0)?);
            let choice = Choice {
                id,
                field: FieldId(row.get(1)?),
                name: row.get(2)?,
                colour: Colour::from_code(row.get(3)?).unwrap_or(Colour::Default),
                order_key: row.get(4)?,
            };
            Ok((id, choice))
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut views: Vec<View> = db
        .prepare_cached(
            "SELECT id, name, layout, settings, order_key FROM database_view \
             WHERE database_id = ?1 ORDER BY order_key, id",
        )?
        .query_map([id.0], |row| {
            Ok(View {
                id: ViewId(row.get(0)?),
                name: row.get(1)?,
                layout: Layout::from_code(row.get(2)?).unwrap_or(Layout::Table),
                settings: serde_json::from_str(row.get_ref(3)?.as_str()?).unwrap_or_default(),
                order_key: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    // A view always shows the rows, also when the file lost its views. The file gets this one with its
    // first change. Each load gives the same id, thus two loads of the same file are equal.
    if views.is_empty() {
        views.push(View {
            id: ViewId(id.0),
            ..new_view(Layout::Table, "")
        });
    }

    let mut values: HashMap<PageId, Vec<(FieldId, Value)>> = HashMap::new();
    let mut query =
        db.prepare_cached("SELECT page_id, value FROM field_value WHERE field_id = ?1")?;
    for field in &fields {
        let mut rows = query.query([field.id.0])?;
        while let Some(row) = rows.next()? {
            if let Some(value) = from_sql(field.kind, row.get_ref(1)?) {
                let values = values.entry(PageId(row.get(0)?)).or_default();
                values.push((field.id, value));
            }
        }
    }
    Ok(DatabaseContent {
        id,
        fields,
        choices,
        views,
        values,
    })
}

/// Fails when the database is not as in `known`. `None` is a caller that needs no check.
pub(in crate::databases) fn check(db: &Connection, known: Option<DatabaseContent>) -> Result<()> {
    match known {
        Some(known) if load(db, known.id)? != known => Err(Error::Changed),
        _ => Ok(()),
    }
}
