//! What: This file is responsible for the SQL of a copy of a page with fields. A copy of a row keeps its
//! values, and a copy of a database has copies of its fields, its views, and its rows.
//! Why: Duplicate must give a page that works alone. If a copy used the fields of the first database, a
//! change in one would change the other.
//! How: `pages::duplicate` calls `copy_fields` in its transaction, after it made the page. The rows get
//! copies with `copy_page`, and `DatabaseContent::copied` gives the changes that make the content with
//! new ids. A row that is a database itself is copied in the same way. A list of the databases to copy,
//! and not a call of itself, thus damaged rows that make a loop also end.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use uuid::Uuid;

use super::{load, values::from_sql, write};
use crate::{
    Page, PageId, PagePlace,
    databases::{Change, FieldId, FieldKind},
    pages::service::copy_page,
};

/// Copies what the page `id` has in the databases to its copy `copy`: the values, when it is a row, and
/// the content, when it is a database. Returns the copies of the rows, and the values of the copy as
/// changes. The caller has the transaction.
pub(crate) fn copy_fields(
    db: &Connection,
    id: PageId,
    copy: PageId,
) -> rusqlite::Result<(Vec<Page>, Vec<Change>)> {
    db.prepare_cached(
        "INSERT INTO field_value (field_id, page_id, value) \
         SELECT field_id, ?2, value FROM field_value WHERE page_id = ?1",
    )?
    .execute((id.0, copy.0))?;
    let values = db
        .prepare_cached(
            "SELECT field_id, kind, target_id, value FROM field_value \
             JOIN database_field ON database_field.id = field_id WHERE page_id = ?1",
        )?
        .query_map([copy.0], |row| {
            let kind = FieldKind::from_code(row.get(1)?, row.get::<_, Option<_>>(2)?.map(PageId));
            let value = kind.and_then(|kind| from_sql(kind, row.get_ref(3).ok()?));
            Ok(Change::Value(copy, FieldId(row.get(0)?), value))
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut copies = Vec::new();
    let mut seen = HashSet::from([id]);
    let mut waiting = vec![(id, copy)];
    while let Some((id, copy)) = waiting.pop() {
        let content = load(db, id)?;
        // A page that is not a database. The pages inside it have no copy.
        if content.fields.is_empty() {
            continue;
        }
        let rows: Vec<(PageId, String, String)> = db
            .prepare_cached(
                "SELECT id, title, tree_key FROM page \
                 WHERE parent_id = ?1 AND trashed_at IS NULL ORDER BY tree_key, id",
            )?
            .query_map([id.0], |row| {
                Ok((PageId(row.get(0)?), row.get(1)?, row.get(2)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut new_ids = HashMap::new();
        for (row, title, tree_key) in rows {
            let place = PagePlace {
                id: PageId(Uuid::now_v7()),
                parent: Some(copy),
                tree_key,
            };
            let page = copy_page(db, row, &title, place)?;
            new_ids.insert(row, page.id);
            if page.is_database && seen.insert(row) {
                waiting.push((row, page.id));
            }
            copies.push(page);
        }
        write(db, copy, &content.copied(copy, &new_ids))?;
    }
    Ok((copies, values))
}
