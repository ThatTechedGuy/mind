//! What: This file is responsible for the read of a page from a row of the `page` table.
//! Why: the tree, the search, and the open of a page read the same columns. One copy keeps the
//! columns and their order the same, thus two lists never show a different page.
//! How: `COLUMNS` goes first in a SELECT, and `read` makes the page from those columns. A query can
//! have more columns after them, from the index `COUNT`.

use rusqlite::Row;

use crate::{Favourite, Page, PageId, pages::model::time};

/// The columns that `read` reads, for the start of a SELECT.
pub(in crate::pages) const COLUMNS: &str =
    "id, title, icon, parent_id, tree_key, favourite_at, favourite_key, is_database";

/// The number of the columns in `COLUMNS`: the index of the next column of the query.
pub(in crate::pages) const COUNT: usize = 8;

/// Reads the page from the first columns of `row`.
pub(in crate::pages) fn read(row: &Row<'_>) -> rusqlite::Result<Page> {
    // Schema version 10 gave each favourite a key, thus the two columns are NULL together.
    let favourite = match (row.get::<_, Option<i64>>(5)?, row.get(6)?) {
        (Some(since), Some(key)) => Some(Favourite {
            since: time(since),
            key,
        }),
        _ => None,
    };
    Ok(Page {
        id: PageId(row.get(0)?),
        title: row.get(1)?,
        icon: row.get(2)?,
        parent: row.get::<_, Option<_>>(3)?.map(PageId),
        tree_key: row.get(4)?,
        favourite,
        is_database: row.get(7)?,
    })
}
