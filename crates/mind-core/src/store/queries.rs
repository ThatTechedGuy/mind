//! What: the SQL of the notes API: one method of `Store` for each query.
//! Why: the SQL stays in one file, next to the schema, and out of the public API.
//! How: each method sends one job to the store thread. A job that writes uses one transaction,
//! thus a crash leaves all of the change or none of it. `prepare_cached` parses each SQL text
//! one time for the life of the connection.

use rusqlite::Connection;
use uuid::Uuid;

use super::Store;
use crate::{Page, PageId, Result};

impl Store {
    /// Returns all the pages, in the order that they were made.
    pub(crate) fn list_pages(&self) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.call(|db: &mut Connection| {
            // UUIDv7 ids sort in the order that they were made.
            let mut query = db.prepare_cached("SELECT id, title FROM page ORDER BY id")?;
            let pages = query
                .query_map([], |row| {
                    Ok(Page {
                        id: PageId(row.get(0)?),
                        title: row.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(pages)
        })
    }

    /// Adds a page with one block for each paragraph, in one transaction. An empty list gives
    /// one empty block.
    pub(crate) fn add_page(
        &self,
        title: String,
        mut paragraphs: Vec<String>,
    ) -> impl Future<Output = Result<PageId>> + use<> {
        if paragraphs.is_empty() {
            paragraphs.push(String::new());
        }
        self.call(move |db: &mut Connection| {
            let id = PageId(Uuid::now_v7());
            let transaction = db.transaction()?;
            transaction
                .prepare_cached("INSERT INTO page (id, title) VALUES (?1, ?2)")?
                .execute((id.0, &title))?;
            {
                let mut insert = transaction.prepare_cached(
                    "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, ?3, ?4)",
                )?;
                for (index, text) in paragraphs.iter().enumerate() {
                    insert.execute((Uuid::now_v7(), id.0, order_key(index), text))?;
                }
            }
            transaction.commit()?;
            Ok(id)
        })
    }
}

/// The order key of the block at `index` in a new page: 8 hexadecimal digits, from 1. Keys of
/// the same length sort as text in the same order as their numbers. A key for a new block
/// between two keys is longer: "00000001" < "000000018" < "00000002".
fn order_key(index: usize) -> String {
    format!("{:08x}", index + 1)
}
