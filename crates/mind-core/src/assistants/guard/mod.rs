//! What: This file is responsible for the guard of the changes of assistants. It checks the access,
//! keeps the old and the new values for Undo, and marks the blocks that changed.
//! Why: each service writes other tables. A check in each of them would miss one some day, and then an
//! assistant could write where the user does not let it.
//! How: triggers of this connection write each value that the job changes to the temporary table
//! `touched`, whatever statement changes it. After the job, the guard looks at these values. When one is
//! not in the allowed pages, the job fails, and the transaction takes all of it back. The triggers are
//! there only during the job, thus the changes of the user cost nothing.

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

use mind_editor::BlockKind;
use rusqlite::{Connection, OptionalExtension as _};
use uuid::Uuid;

use super::{Access, AccessMode, RequestId, requests::oldest};
use crate::{
    Error, PageId, Result,
    pages::{model::TRASH_TIME, service::now},
};

/// A table whose values an assistant can change.
pub(super) struct Table {
    pub(super) name: &'static str,
    /// The columns of the key.
    pub(super) key: &'static [&'static str],
    /// The page that the row is a part of. `@` is the row.
    page: &'static str,
    /// The columns to check. The time of the last open and the title that the links still show are not
    /// here, because no change of an assistant is only one of them.
    pub(super) columns: &'static [&'static str],
}

/// The tables. The first column of each is never NULL, thus it tells whether the row was there.
pub(super) const TABLES: &[Table] = &[
    Table {
        name: "page",
        key: &["id"],
        page: "@.id",
        columns: &[
            "id",
            "title",
            "icon",
            "trashed_at",
            "parent_id",
            "tree_key",
            "favourite_at",
            "favourite_key",
            "is_database",
            // A save of the same text changes only the time, and it also needs the access.
            "edited_at",
        ],
    },
    Table {
        name: "block",
        key: &["id"],
        page: "@.page_id",
        columns: &[
            "id",
            "page_id",
            "order_key",
            "text",
            "kind",
            "depth",
            "styles",
            "data",
            "asset",
        ],
    },
    Table {
        name: "database_field",
        key: &["id"],
        page: "@.database_id",
        columns: &[
            "id",
            "database_id",
            "name",
            "kind",
            "target_id",
            "order_key",
        ],
    },
    Table {
        name: "database_choice",
        key: &["id"],
        // It is NULL when the field went first. Then the guard checks the field.
        page: "(SELECT database_id FROM database_field WHERE id = @.field_id)",
        columns: &["id", "field_id", "name", "colour", "order_key"],
    },
    Table {
        name: "database_view",
        key: &["id"],
        page: "@.database_id",
        columns: &[
            "id",
            "database_id",
            "name",
            "layout",
            "settings",
            "order_key",
        ],
    },
    Table {
        name: "field_value",
        key: &["field_id", "page_id"],
        page: "@.page_id",
        columns: &["field_id", "page_id", "value"],
    },
    Table {
        name: "person",
        key: &["id"],
        page: "NULL",
        columns: &["id", "name"],
    },
    Table {
        name: "setting",
        key: &["name"],
        page: "NULL",
        columns: &["name", "value"],
    },
];

/// The columns of a block that make one value together: styles are places in the text, and the data fits the
/// kind.
const TOGETHER: [&[&str]; 2] = [&["text", "styles"], &["kind", "data", "asset"]];

/// The changes of a row that have a trigger.
const EVENTS: [&str; 3] = ["INSERT", "UPDATE", "DELETE"];

/// Reads the access that the user gives to assistants.
pub(super) fn access(db: &Connection) -> rusqlite::Result<Access> {
    let (mode, everywhere): (i64, bool) = db
        .prepare_cached("SELECT mode, everywhere FROM assistant_access")?
        .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let pages = db
        .prepare_cached("SELECT page_id FROM assistant_page")?
        .query_map([], |row| row.get(0).map(PageId))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Access {
        mode: AccessMode::from_code(mode),
        pages: (!everywhere).then_some(pages),
    })
}

/// Runs `job`, a change of the assistant `author` that `summary` tells, with the access of the user. The
/// caller has the transaction, and takes it back after an error.
pub(crate) fn guard<T>(
    db: &Connection,
    (author, summary): (&str, &str),
    request: Option<RequestId>,
    job: impl FnOnce(&Connection) -> Result<T>,
) -> Result<T> {
    let Access { mode, pages } = access(db)?;
    if mode == AccessMode::OnlyRead {
        return Err(Error::AssistantsOnlyRead);
    }
    db.execute_batch(&start())?;
    let result = job(db)?;
    db.execute_batch(&stop())?;
    let deleted_a_page = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM touched \
         WHERE kind = 'page' AND name = 'id' AND after IS NULL)",
        [],
        |row| row.get(0),
    )?;
    if deleted_a_page {
        return Err(Error::OnlyTheUser);
    }
    if pages.is_some() && is_outside(db)? {
        return Err(Error::OutsideAllowedPages);
    }
    // The last check, thus an assistant that tries the change with no request learns first what is wrong
    // with it. Then it asks the user only for a change that works.
    if mode == AccessMode::Ask {
        use_request(db, author, request)?;
    }
    keep(db, author, summary)?;
    db.execute_batch("DROP TABLE temp.touched")?;
    Ok(result)
}

/// Uses up the yes of the user to `request`, thus it allows one change only.
fn use_request(db: &Connection, author: &str, request: Option<RequestId>) -> Result<()> {
    let request = request.ok_or(Error::NotAllowedYet)?;
    db.prepare_cached(
        "DELETE FROM assistant_request \
         WHERE id = ?1 AND author = ?2 AND answer = 1 AND made_at >= ?3 RETURNING 1",
    )?
    .query_row((request.0, author, oldest(now())), |_| Ok(()))
    .optional()?
    .ok_or(Error::NotAllowedYet)
}

/// The SQL that makes the table `touched` and the triggers that fill it.
fn start() -> String {
    let mut sql = String::from(
        "CREATE TEMP TABLE touched (kind TEXT, row TEXT, name TEXT, page_id BLOB, before ANY, \
         after ANY, PRIMARY KEY (kind, row, name)) STRICT, WITHOUT ROWID;",
    );
    for table in TABLES {
        for event in EVENTS {
            let row = if event == "DELETE" { "old" } else { "new" };
            let keys = table.key.iter().map(|key| format!("hex({row}.{key})"));
            let key = keys.collect::<Vec<_>>().join(" || ");
            let page = table.page.replace('@', row);
            let values = table.columns.iter().map(|column| {
                let (before, after) = match event {
                    "INSERT" => ("NULL".to_owned(), format!("new.{column}")),
                    "UPDATE" => (format!("old.{column}"), format!("new.{column}")),
                    _ => (format!("old.{column}"), "NULL".to_owned()),
                };
                format!(
                    "SELECT '{}', {key}, '{column}', {page}, {before}, {after} \
                     WHERE {before} IS NOT {after}",
                    table.name
                )
            });
            let values = values.collect::<Vec<_>>().join(" UNION ALL ");
            // A second change of one value keeps the value from before the first one.
            let _ = write!(
                sql,
                "CREATE TEMP TRIGGER touched_{0}_{event} AFTER {event} ON main.{0} BEGIN \
                 INSERT INTO touched {values} \
                 ON CONFLICT (kind, row, name) DO UPDATE SET after = excluded.after; END;",
                table.name
            );
        }
    }
    sql
}

/// The SQL that removes the triggers.
fn stop() -> String {
    let mut sql = String::new();
    for table in TABLES {
        for event in EVENTS {
            let _ = write!(sql, "DROP TRIGGER temp.touched_{}_{event};", table.name);
        }
    }
    sql
}

/// Whether the job changed a page that is not in the allowed pages. A page that moved must come from an
/// allowed page and go to one, thus an allowed page itself stays at its place. The settings are in no page.
fn is_outside(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "WITH RECURSIVE \
         place (id) AS ( \
             SELECT page_id FROM touched WHERE page_id IS NOT NULL \
             UNION SELECT before FROM touched AS moved WHERE kind = 'page' AND name = 'parent_id' \
                 AND NOT EXISTS (SELECT 1 FROM touched WHERE kind = 'page' AND name = 'id' \
                                 AND row = moved.row) \
             UNION SELECT after FROM touched AS moved WHERE kind = 'page' AND name = 'parent_id' \
             UNION SELECT NULL FROM touched WHERE kind IN ('person', 'setting')), \
         inside (id) AS ( \
             SELECT page_id FROM assistant_page \
             UNION SELECT page.id FROM inside CROSS JOIN page ON page.parent_id = inside.id) \
         SELECT EXISTS (SELECT 1 FROM place WHERE id IS NULL OR id NOT IN (SELECT id FROM inside))",
        [],
        |row| row.get(0),
    )
}

/// Keeps the values of the change for Undo, as long as the Trash keeps a page, and marks its blocks. A job
/// that changed nothing leaves no change.
fn keep(db: &Connection, author: &str, summary: &str) -> rusqlite::Result<()> {
    let (id, now) = (Uuid::now_v7(), now());
    db.prepare_cached("DELETE FROM assistant_change WHERE made_at < ?1")?
        .execute([now - TRASH_TIME.as_millis() as i64])?;
    db.prepare_cached(
        "INSERT INTO assistant_change (id, author, summary, made_at) \
         SELECT ?1, ?2, ?3, ?4 WHERE EXISTS \
         (SELECT 1 FROM touched WHERE before IS NOT after AND name <> 'edited_at')",
    )?
    .execute((id, author, summary, now))?;
    // Undo is a change also, thus the time of the last change does not go back. Undo of a new page only moves it
    // to the Trash, thus its text and its values are not kept.
    db.execute(
        "INSERT INTO assistant_cell (change_id, kind, row, name, page_id, before, after) \
         SELECT ?1, kind, row, name, page_id, before, after FROM touched \
         WHERE before IS NOT after AND name <> 'edited_at' AND (kind = 'page' \
             OR coalesce(page_id, x'') NOT IN (SELECT page_id FROM touched \
                 WHERE kind = 'page' AND name = 'id' AND before IS NULL))",
        [id],
    )?;
    for columns in TOGETHER {
        let names = format!("'{}'", columns.join("', '"));
        for column in columns {
            db.prepare_cached(&format!(
                "INSERT OR IGNORE INTO assistant_cell (change_id, kind, row, name, page_id, before, after) \
                 SELECT ?1, 'block', cell.row, '{column}', cell.page_id, block.{column}, block.{column} \
                 FROM assistant_cell AS cell JOIN block ON block.id = unhex(cell.row) \
                 WHERE cell.change_id = ?1 AND cell.kind = 'block' AND cell.name IN ({names})"
            ))?
            .execute([id])?;
        }
    }
    // Undo needs the page as it was when a block came, went, or moved in a page with a table: the user can change
    // the table since, and then nothing else tells the row and the column of a cell. One value has all of it.
    // shortcut: 300 new rows, one by one, in a table of 200 rows and 6 columns keep about 40 MB for 30 days. Keep
    // only the difference from the change before if assistants write logs in tables.
    db.prepare_cached(
        "INSERT INTO assistant_cell (change_id, kind, row, name, page_id, before) \
         SELECT ?1, 'page_blocks', hex(page_id), 'places', page_id, \
             json_group_array(json_array(hex(id), order_key, kind, depth)) FROM block \
         WHERE page_id IN (SELECT page_id FROM touched \
                 WHERE kind = 'block' AND name IN ('id', 'order_key')) \
             AND page_id NOT IN (SELECT page_id FROM touched \
                 WHERE kind = 'page' AND name = 'id' AND before IS NULL) \
         GROUP BY page_id HAVING max(kind = ?2) OR page_id IN (SELECT page_id FROM touched \
             WHERE kind = 'block' AND name = 'kind' AND before = ?2)",
    )?
    .execute((id, BlockKind::Table(mind_editor::Table::NEW).code()))?;
    // A new order key alone, such as after a move of another block, shows nothing new in the block.
    db.execute(
        "INSERT OR REPLACE INTO assistant_mark (block_id, author) \
         SELECT DISTINCT block.id, ?1 FROM touched JOIN block ON block.id = unhex(touched.row) \
         WHERE touched.kind = 'block' AND before IS NOT after AND name <> 'order_key'",
        [author],
    )?;
    Ok(())
}
