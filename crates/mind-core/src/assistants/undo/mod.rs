//! What: This file is responsible for Undo of one change of an assistant.
//! Why: the user can see the change some minutes later, and can have changed the same page since. Undo
//! must take back only what the assistant did.
//! How: `assistant_cell` has each value before and after the change. A value goes back when it is still
//! the value that the assistant left. The text of a page goes through `mind_editor::merge`, with the text
//! after the change as the start of both sides, thus the new text of the user stays also in the same
//! block. A page that the assistant made goes to the Trash, because the user can have written in it. The
//! pages that the user put into it move to its place first. A new field or choice stays when the user gave
//! it a value since. A new type of a field stays when the user used it since: see `keep_used_kinds`.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use mind_editor::{Block, BlockId, Document, merge};
use rusqlite::{
    Connection, OptionalExtension as _, Row,
    types::{Value, ValueRef},
};
use uuid::Uuid;

use super::{
    ChangeId,
    guard::{TABLES, Table},
};
use crate::{
    PageId, PagePlace, Result,
    databases::{FieldKind, Value as FieldValue, from_sql},
    history,
    pages::{
        service::{now, write_title},
        storage::{
            blocks,
            trash::trash_pages,
            tree::{last_tree_key, move_pages},
        },
    },
};

/// The pages that the change `?1` made.
const MADE_PAGES: &str = "SELECT page_id FROM assistant_cell \
     WHERE change_id = ?1 AND kind = 'page' AND name = 'id' AND before IS NULL";

/// Takes the change `id` back, as a change of `author`. The caller has the transaction.
pub(super) fn undo(db: &Connection, id: ChangeId, author: Option<&str>) -> Result<()> {
    let now = now();
    let made: Vec<PageId> = db
        .prepare_cached(MADE_PAGES)?
        .query_map([id.0], |row| row.get(0).map(PageId))?
        .collect::<rusqlite::Result<_>>()?;
    undo_pages(db, id, author)?;
    keep_used_kinds(db, id)?;
    forget_misfits(db, id)?;
    undo_databases(db, id)?;
    undo_settings(db, id)?;
    let texts: Vec<PageId> = db
        .prepare_cached(&format!(
            "SELECT DISTINCT page_id FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id NOT IN ({MADE_PAGES})"
        ))?
        .query_map([id.0], |row| row.get(0).map(PageId))?
        .collect::<rusqlite::Result<_>>()?;
    for page in texts {
        undo_text(db, id, page, author, now)?;
    }
    free_pages(db, &made)?;
    trash_pages(db, &made, now)?;
    db.prepare_cached(&format!(
        "DELETE FROM assistant_mark WHERE block_id IN (SELECT unhex(row) FROM assistant_cell \
         WHERE change_id = ?1 AND kind = 'block' \
         UNION ALL SELECT id FROM block WHERE page_id IN ({MADE_PAGES}))"
    ))?
    .execute([id.0])?;
    db.prepare_cached("DELETE FROM assistant_change WHERE id = ?1")?
        .execute([id.0])?;
    Ok(())
}

/// Moves the pages of the user out of the branches of `made`, which go to the Trash. They go to the end of the
/// pages around the branch. A row stays in its database, because its values are there.
fn free_pages(db: &Connection, made: &[PageId]) -> Result<()> {
    let mut inside = db.prepare_cached(
        "SELECT id, EXISTS (SELECT 1 FROM assistant_cell WHERE page_id = page.id \
             AND kind = 'page' AND name = 'id' AND before IS NULL) \
         FROM page WHERE parent_id = ?1 AND trashed_at IS NULL \
         AND NOT (SELECT is_database FROM page WHERE id = ?1) ORDER BY tree_key, id",
    )?;
    let (mut next, mut gone, mut of_user) = (made.to_vec(), HashSet::new(), Vec::new());
    while let Some(page) = next.pop() {
        if !gone.insert(page) {
            continue;
        }
        for found in inside.query_map([page.0], |row| Ok((PageId(row.get(0)?), row.get(1)?)))? {
            match found? {
                (id, true) => next.push(id),
                (id, false) => of_user.push((id, page)),
            }
        }
    }
    let mut above = db.prepare_cached(
        "SELECT id FROM page WHERE id = (SELECT parent_id FROM page WHERE id = ?1)",
    )?;
    for (id, page) in of_user {
        let mut parent = Some(page);
        while let Some(page) = parent.filter(|page| gone.contains(page)) {
            let next = above.query_row([page.0], |row| row.get(0)).optional()?;
            parent = next.map(PageId);
        }
        let tree_key = last_tree_key(db, parent)?;
        let place = PagePlace {
            id,
            parent,
            tree_key,
        };
        move_pages(db, &[place])?;
    }
    Ok(())
}

/// Takes back the titles, the icons, the places, the favourites, and the moves to the Trash of the pages
/// that were there before the change.
fn undo_pages(db: &Connection, id: ChangeId, author: Option<&str>) -> Result<()> {
    let mut cells: HashMap<PageId, HashMap<String, (Value, Value)>> = HashMap::new();
    let mut query = db.prepare_cached(&format!(
        "SELECT page_id, name, before, after FROM assistant_cell \
         WHERE change_id = ?1 AND kind = 'page' AND page_id NOT IN ({MADE_PAGES})"
    ))?;
    let mut rows = query.query([id.0])?;
    while let Some(row) = rows.next()? {
        let values = cells.entry(PageId(row.get(0)?)).or_default();
        values.insert(row.get(1)?, (row.get(2)?, row.get(3)?));
    }
    let mut places = Vec::new();
    for (page, cells) in &cells {
        // The value of the column now. A page that was deleted for ever has none.
        let value = |name: &str| -> rusqlite::Result<Option<Value>> {
            let sql = format!("SELECT {name} FROM page WHERE id = ?1");
            let mut query = db.prepare_cached(&sql)?;
            let mut rows = query.query([page.0])?;
            rows.next()?.map(|row| row.get(0)).transpose()
        };
        // The old value, when the user did not change it since.
        let old = |name: &str| -> rusqlite::Result<Option<&Value>> {
            let Some((before, after)) = cells.get(name) else {
                return Ok(None);
            };
            Ok((value(name)?.as_ref() == Some(after)).then_some(before))
        };
        let set = |name: &str, new: &Value| {
            db.prepare_cached(&format!("UPDATE page SET {name} = ?2 WHERE id = ?1"))?
                .execute((page.0, new))
        };
        if let Some(Value::Text(title)) = old("title")? {
            write_title(db, *page, title, author)?;
        }
        for name in ["icon", "trashed_at"] {
            if let Some(before) = old(name)? {
                set(name, before)?;
            }
        }
        // The two values of a favourite go together. A new place in the favourites is only a new key.
        if cells.contains_key("favourite_at") {
            if let Some(before) = old("favourite_at")? {
                set("favourite_at", before)?;
                if let Some((before, _)) = cells.get("favourite_key") {
                    set("favourite_key", before)?;
                }
            }
        } else if let Some(before) = old("favourite_key")? {
            set("favourite_key", before)?;
        }
        // The parent and the key also go together.
        let name = match cells.contains_key("parent_id") {
            true => "parent_id",
            false => "tree_key",
        };
        if old(name)?.is_some() {
            let before = |name: &str| match cells.get(name) {
                Some((before, _)) => Ok(Some(before.clone())),
                None => value(name),
            };
            if let Some(Value::Text(tree_key)) = before("tree_key")? {
                let parent = match before("parent_id")? {
                    Some(Value::Blob(parent)) => Uuid::from_slice(&parent).ok().map(PageId),
                    _ => None,
                };
                places.push(PagePlace {
                    id: *page,
                    parent,
                    tree_key,
                });
            }
        }
    }
    move_pages(db, &places)
}

/// Takes back the changed blocks of page `page`. The new text of the user stays.
fn undo_text(
    db: &Connection,
    id: ChangeId,
    page: PageId,
    author: Option<&str>,
    now: i64,
) -> Result<()> {
    if !history::before_change(db, page, author, now)? {
        return Ok(());
    }
    let mut query = db.prepare_cached(&format!(
        "SELECT {}, order_key FROM block WHERE page_id = ?1 ORDER BY order_key",
        blocks::COLUMNS
    ))?;
    let rows: Vec<(Block, String)> = query
        .query_map([page.0], |row| {
            Ok((blocks::read(row)?, row.get("order_key")?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let touched: HashSet<BlockId> = db
        .prepare_cached(
            "SELECT DISTINCT unhex(row) FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2",
        )?
        .query_map((id.0, page.0), |row| row.get(0).map(BlockId::from_uuid))?
        .collect::<rusqlite::Result<_>>()?;
    // The page before or after the change. A block that the assistant did not touch is as it is now.
    // shortcut: when the page got new order keys since, the blocks that come back can be at another
    // place. Keep the order in the change if a user sees it.
    let side = |side: &str| -> rusqlite::Result<Document> {
        let mut blocks: Vec<(Block, String)> = rows.clone();
        blocks.retain(|(block, _)| !touched.contains(&block.id()));
        let columns = blocks::COLUMNS.split(", ").chain(["order_key"]);
        let columns = columns.map(|column| {
            format!("iif(max(name = '{column}'), max(iif(name = '{column}', cell.{side}, NULL)), block.{column}) AS {column}")
        });
        let columns = columns.collect::<Vec<_>>().join(", ");
        // A block that the user removed since has no `id`, thus it does not come back.
        let mut query = db.prepare_cached(&format!(
            "SELECT * FROM (SELECT {columns} FROM assistant_cell AS cell \
             LEFT JOIN block ON block.id = unhex(cell.row) \
             WHERE change_id = ?1 AND cell.kind = 'block' AND cell.page_id = ?2 \
             GROUP BY cell.row) WHERE id IS NOT NULL"
        ))?;
        let changed = query.query_map((id.0, page.0), |row| {
            Ok((blocks::read(row)?, row.get("order_key")?))
        })?;
        for block in changed {
            blocks.push(block?);
        }
        blocks.sort_by(|(_, a), (_, b)| a.cmp(b));
        Ok(Document::new(
            blocks.into_iter().map(|(block, _)| block).collect(),
        ))
    };
    let (before, after) = (side("before")?, side("after")?);
    let text = Document::new(rows.into_iter().map(|(block, _)| block).collect());
    blocks::replace(db, page, &merge(&after, &text, &before), now)?;
    Ok(())
}

/// Forgets the new type and the values of each field that must keep its type: the user gave it one more type
/// since, or a value that does not fit the old type. With the old type or the old values, the app would show
/// empty cells.
fn keep_used_kinds(db: &Connection, id: ChangeId) -> rusqlite::Result<()> {
    // A field that the change made or removed has a cell for its `id`.
    let mut fields = db.prepare_cached(
        "SELECT field.id, coalesce(old.kind, field.kind), \
             iif(old.has_target, old.target, field.target_id), field.kind, field.target_id, \
             (old.kind IS NULL OR field.kind IS old.new_kind) \
             AND (NOT old.has_target OR field.target_id IS old.new_target) \
         FROM (SELECT row, max(iif(name = 'kind', before, NULL)) AS kind, \
                 max(iif(name = 'kind', after, NULL)) AS new_kind, \
                 max(name = 'target_id') AS has_target, \
                 max(iif(name = 'target_id', before, NULL)) AS target, \
                 max(iif(name = 'target_id', after, NULL)) AS new_target \
             FROM assistant_cell WHERE change_id = ?1 AND assistant_cell.kind = 'database_field' \
             GROUP BY row HAVING max(name IN ('kind', 'target_id')) AND NOT max(name = 'id')) AS old \
         JOIN database_field AS field ON hex(field.id) = old.row",
    )?;
    let mut newer = db.prepare_cached(
        "SELECT value FROM field_value WHERE field_id = ?2 AND NOT EXISTS ( \
             SELECT 1 FROM assistant_cell AS cell WHERE cell.change_id = ?1 \
             AND cell.kind = 'field_value' \
             AND cell.row = hex(field_value.field_id) || hex(field_value.page_id) \
             AND cell.name = 'value' AND cell.after IS field_value.value)",
    )?;
    let kind = |row: &Row<'_>, at: usize| -> rusqlite::Result<Option<FieldKind>> {
        let target: Option<Uuid> = row.get(at + 1)?;
        Ok(FieldKind::from_code(row.get(at)?, target.map(PageId)))
    };
    let kinds = fields.query_map([id.0], |row| {
        Ok((
            row.get::<_, Uuid>(0)?,
            kind(row, 1)?,
            kind(row, 3)?,
            row.get::<_, bool>(5)?,
        ))
    })?;
    for found in kinds {
        let (field, Some(old), Some(new), is_left) = found? else {
            continue;
        };
        // The ids in a value are choices, or pages of one database.
        let same_ids = old.has_choices() == new.has_choices() && old.target() == new.target();
        let mut keeps = !is_left;
        let mut values = newer.query((id.0, field))?;
        while !keeps && let Some(row) = values.next()? {
            keeps = !same_ids || !fits(old, row.get_ref(0)?);
        }
        if keeps {
            db.prepare_cached(
                "DELETE FROM assistant_cell WHERE change_id = ?1 AND ( \
                     (kind = 'database_field' AND row = hex(?2) AND name IN ('kind', 'target_id')) \
                     OR (kind = 'field_value' AND substr(row, 1, 32) = hex(?2)))",
            )?
            .execute((id.0, field))?;
        }
    }
    Ok(())
}

/// Whether a field of the type `kind` shows all of `value`.
fn fits(kind: FieldKind, value: ValueRef<'_>) -> bool {
    match from_sql(kind, value) {
        Some(FieldValue::Choices(ids)) => ids.len() == 1 || kind == FieldKind::Choices,
        value => value.is_some(),
    }
}

/// Forgets each old value that does not fit the type that the user gave its field since. The cell would show
/// empty. After `keep_used_kinds`, a field with a type in the change gets its old type back.
// shortcut: the ids of choices and of pages look the same. An assistant clears a choice, and the user then makes
// the field a link: Undo writes the choice back, and the cell still shows empty. Look for the id if a cell must
// have no hidden value.
fn forget_misfits(db: &Connection, id: ChangeId) -> rusqlite::Result<()> {
    let mut old = db.prepare_cached(
        "SELECT cell.row, field.kind, field.target_id, cell.before FROM assistant_cell AS cell \
         JOIN database_field AS field ON field.id = unhex(substr(cell.row, 1, 32)) \
         WHERE cell.change_id = ?1 AND cell.kind = 'field_value' AND cell.name = 'value' \
         AND cell.before IS NOT NULL AND NOT EXISTS (SELECT 1 FROM assistant_cell AS kind \
             WHERE kind.change_id = ?1 AND kind.kind = 'database_field' \
             AND kind.row = hex(field.id) AND kind.name = 'kind')",
    )?;
    let misfits = old.query_map([id.0], |row| {
        let target = row.get::<_, Option<Uuid>>(2)?.map(PageId);
        let kind = FieldKind::from_code(row.get(1)?, target);
        let value = row.get_ref(3)?;
        let fits = kind.is_none_or(|kind| fits(kind, value));
        Ok((!fits).then_some(row.get::<_, String>(0)?))
    })?;
    for row in misfits
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
    {
        db.prepare_cached(
            "DELETE FROM assistant_cell WHERE change_id = ?1 AND kind = 'field_value' AND row = ?2",
        )?
        .execute((id.0, row))?;
    }
    Ok(())
}

/// Takes back the fields, the choices, the views, and the values of the databases.
fn undo_databases(db: &Connection, id: ChangeId) -> rusqlite::Result<()> {
    let tables: Vec<&Table> = TABLES
        .iter()
        .filter(|table| !["page", "block", "person", "setting"].contains(&table.name))
        .collect();
    // The rows that the change removed come back, and the changed values. A field comes before its
    // choices and its values.
    for table in &tables {
        let (name, columns) = (table.name, table.columns.join(", "));
        let old = table
            .columns
            .iter()
            .map(|column| format!("max(iif(name = '{column}', before, NULL)) AS {column}"));
        let old = old.collect::<Vec<_>>().join(", ");
        let parent = match name {
            "database_choice" => "field_id IN (SELECT id FROM database_field)",
            "field_value" => {
                "field_id IN (SELECT id FROM database_field) AND page_id IN (SELECT id FROM page)"
            }
            _ => "database_id IN (SELECT id FROM page)",
        };
        db.prepare_cached(&format!(
            "INSERT OR IGNORE INTO {name} ({columns}) SELECT {columns} FROM ( \
                 SELECT {old} FROM assistant_cell WHERE change_id = ?1 AND kind = '{name}' \
                 GROUP BY row HAVING max(name = '{0}' AND after IS NULL)) WHERE {parent}",
            table.columns[0]
        ))?
        .execute([id.0])?;
        for column in table.columns {
            db.prepare_cached(&format!(
                "UPDATE {name} SET {column} = cell.before FROM assistant_cell AS cell \
                 WHERE cell.change_id = ?1 AND cell.kind = '{name}' AND cell.name = '{column}' \
                 AND {name}.{column} IS cell.after AND {} \
                 AND NOT EXISTS (SELECT 1 FROM assistant_cell AS made WHERE made.change_id = ?1 \
                     AND made.kind = cell.kind AND made.row = cell.row AND made.name = '{}' \
                     AND (made.before IS NULL OR made.after IS NULL))",
                key_is(table),
                table.columns[0]
            ))?
            .execute([id.0])?;
        }
    }
    // The rows that the change made go. A database that the change made goes to the Trash with all its
    // rows. The values go first, thus a field and a choice see only the values of the user.
    for table in tables.iter().rev() {
        let name = table.name;
        let view_is_left = table.columns.iter().map(|column| {
            format!(
                "{name}.{column} IS (SELECT after FROM assistant_cell AS made \
                 WHERE made.change_id = ?1 AND made.kind = cell.kind AND made.row = cell.row \
                 AND made.name = '{column}')"
            )
        });
        let view_is_left = view_is_left.collect::<Vec<_>>().join(" AND ");
        let unused = match name {
            "field_value" => "field_value.value IS cell.after",
            "database_choice" => {
                "NOT EXISTS (SELECT 1 FROM field_value WHERE field_id = database_choice.field_id \
                 AND instr(value, database_choice.id))"
            }
            "database_field" => {
                "NOT EXISTS (SELECT 1 FROM field_value WHERE field_id = database_field.id)"
            }
            // A view that the user changed since stays.
            _ => &view_is_left,
        };
        let last = table.columns[table.columns.len() - 1];
        let column = if name == "field_value" { last } else { "id" };
        db.prepare_cached(&format!(
            "DELETE FROM {name} WHERE EXISTS (SELECT 1 FROM assistant_cell AS cell \
             WHERE cell.change_id = ?1 AND cell.kind = '{name}' AND cell.name = '{column}' \
             AND cell.before IS NULL AND cell.row = {} \
             AND cell.page_id NOT IN ({MADE_PAGES}) AND {unused})",
            table
                .key
                .iter()
                .map(|key| format!("hex({name}.{key})"))
                .collect::<Vec<_>>()
                .join(" || ")
        ))?
        .execute([id.0])?;
    }
    Ok(())
}

/// Takes back the name of the user and the settings. The app then applies the old settings.
fn undo_settings(db: &Connection, id: ChangeId) -> rusqlite::Result<()> {
    for sql in [
        "UPDATE person SET name = cell.before FROM assistant_cell AS cell \
         WHERE cell.change_id = ?1 AND cell.kind = 'person' AND cell.row = hex(person.id) \
         AND person.name IS cell.after",
        "UPDATE setting SET value = cell.before, asked = 1 FROM assistant_cell AS cell \
         WHERE cell.change_id = ?1 AND cell.kind = 'setting' AND cell.row = hex(setting.name) \
         AND setting.value IS cell.after",
    ] {
        db.prepare_cached(sql)?.execute([id.0])?;
    }
    Ok(())
}

/// The SQL that finds the row of `table` that `cell.row` names, with the index of its key. Each part of
/// the key is a UUID, which has 32 hexadecimal digits.
fn key_is(table: &Table) -> String {
    let parts = table.key.iter().enumerate().map(|(index, key)| {
        let start = index * 32 + 1;
        format!(
            "{}.{key} = unhex(substr(cell.row, {start}, 32))",
            table.name
        )
    });
    parts.collect::<Vec<_>>().join(" AND ")
}
