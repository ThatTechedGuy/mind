//! What: the SQL of the notes API: one method of `Store` for each query.
//! Why: the SQL stays in one file, next to the schema, and out of the public API.
//! How: each method sends one job to the store thread. A job that writes uses one transaction,
//! thus a crash leaves all of the change or none of it. `prepare_cached` parses each SQL text
//! one time for the life of the connection.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mind_editor::{Block, BlockId, Document};
use rusqlite::Connection;
use uuid::Uuid;

use super::Store;
use crate::{Page, PageId, PageStats, Person, PersonId, Result};

impl Store {
    /// Returns all the pages that are not in the Trash, in the order that they were made.
    pub(crate) fn list_pages(&self) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.call(|db: &mut Connection| {
            // UUIDv7 ids sort in the order that they were made.
            let mut query = db.prepare_cached(
                "SELECT id, title, favourite_at, icon FROM page WHERE trashed_at IS NULL \
                 ORDER BY id",
            )?;
            let pages = query
                .query_map([], |row| {
                    Ok(Page {
                        id: PageId(row.get(0)?),
                        title: row.get(1)?,
                        favourite: time(row.get(2)?),
                        icon: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(pages)
        })
    }

    /// Returns the page with this id and its blocks, in their order on the page, and keeps the
    /// time of this open for the lists of recent pages.
    pub(crate) fn load_page(
        &self,
        id: PageId,
    ) -> impl Future<Output = Result<(Page, Document)>> + use<> {
        let now = now();
        self.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET opened_at = ?2 WHERE id = ?1")?
                .execute((id.0, now))?;
            // The jobs run one after the other on one connection, thus no write comes between
            // the two reads, and they need no transaction.
            let (title, favourite, icon) = db
                .prepare_cached("SELECT title, favourite_at, icon FROM page WHERE id = ?1")?
                .query_row([id.0], |row| {
                    Ok((row.get(0)?, time(row.get(1)?), row.get(2)?))
                })?;
            // The `UNIQUE (page_id, order_key)` index gives the rows in order, with no sort.
            let blocks = db
                .prepare_cached("SELECT id, text FROM block WHERE page_id = ?1 ORDER BY order_key")?
                .query_map([id.0], |row| {
                    Ok(Block::new(BlockId::from_uuid(row.get(0)?), row.get(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((
                Page {
                    id,
                    title,
                    favourite,
                    icon,
                },
                Document::new(blocks),
            ))
        })
    }

    /// Sets the title of the page.
    pub(crate) fn rename_page(
        &self,
        id: PageId,
        title: String,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET title = ?2, edited_at = ?3 WHERE id = ?1")?
                .execute((id.0, &title, now()))?;
            Ok(())
        })
    }

    /// Sets the icon of the page. `None` removes it.
    pub(crate) fn set_page_icon(
        &self,
        id: PageId,
        icon: Option<String>,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET icon = ?2, edited_at = ?3 WHERE id = ?1")?
                .execute((id.0, &icon, now()))?;
            Ok(())
        })
    }

    /// Returns the time of the last change of the page, and the count of the words and the
    /// characters of its text.
    pub(crate) fn page_stats(&self, id: PageId) -> impl Future<Output = Result<PageStats>> + use<> {
        self.call(move |db: &mut Connection| {
            let edited: Option<i64> = db
                .prepare_cached("SELECT edited_at FROM page WHERE id = ?1")?
                .query_row([id.0], |row| row.get(0))?;
            let edited = match edited {
                Some(milliseconds) => UNIX_EPOCH + Duration::from_millis(milliseconds as u64),
                // A page from an older version has no time: the time that it was made counts.
                None => Page {
                    id,
                    title: String::new(),
                    favourite: None,
                    icon: None,
                }
                .created(),
            };
            let (mut words, mut characters) = (0, 0);
            let mut query = db.prepare_cached("SELECT text FROM block WHERE page_id = ?1")?;
            let mut rows = query.query([id.0])?;
            // The text is read one row at a time, thus a note of 10,000 blocks needs no copy.
            while let Some(row) = rows.next()? {
                let text = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
                words += text.split_whitespace().count();
                characters += text.chars().count();
            }
            Ok(PageStats {
                edited,
                words,
                characters,
            })
        })
    }

    /// Moves the page to the Trash. A page that is already there keeps its first time.
    pub(crate) fn trash_page(&self, id: PageId) -> impl Future<Output = Result<()>> + use<> {
        let now = now();
        self.call(move |db: &mut Connection| {
            db.prepare_cached(
                "UPDATE page SET trashed_at = ?2 WHERE id = ?1 AND trashed_at IS NULL",
            )?
            .execute((id.0, now))?;
            Ok(())
        })
    }

    /// Adds the page to the favourites, or removes it from them. A page that is already a
    /// favourite keeps its first time.
    pub(crate) fn set_favourite(
        &self,
        id: PageId,
        favourite: bool,
    ) -> impl Future<Output = Result<()>> + use<> {
        let now = now();
        self.call(move |db: &mut Connection| {
            if favourite {
                db.prepare_cached(
                    "UPDATE page SET favourite_at = ?2 WHERE id = ?1 AND favourite_at IS NULL",
                )?
                .execute((id.0, now))?;
            } else {
                db.prepare_cached("UPDATE page SET favourite_at = NULL WHERE id = ?1")?
                    .execute([id.0])?;
            }
            Ok(())
        })
    }

    /// Makes a copy of the page and of all its blocks, in one transaction, and returns the copy.
    /// The blocks keep their order and get new ids. A title that is not empty gets " (1)". The
    /// copy keeps the icon, as in Notion.
    pub(crate) fn duplicate_page(&self, id: PageId) -> impl Future<Output = Result<Page>> + use<> {
        self.call(move |db: &mut Connection| {
            let copy = PageId(Uuid::now_v7());
            let transaction = db.transaction()?;
            let (title, icon): (String, Option<String>) = transaction
                .prepare_cached("SELECT title, icon FROM page WHERE id = ?1")?
                .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?)))?;
            // The copy of "Plans" is "Plans (1)". An empty title stays empty, thus the copy
            // also shows "Untitled".
            let title = match title.as_str() {
                "" => title,
                _ => format!("{title} (1)"),
            };
            transaction
                // The copy is a new page, thus its time of the last change is now.
                .prepare_cached(
                    "INSERT INTO page (id, title, icon, edited_at) VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute((copy.0, &title, &icon, now()))?;
            // One statement copies all the blocks inside SQLite, thus a page of 10,000 blocks
            // does not go through Rust one block at a time. The copy keeps the order keys.
            transaction
                .prepare_cached(
                    "INSERT INTO block (id, page_id, order_key, text)
                     SELECT uuid_v7(), ?2, order_key, text FROM block WHERE page_id = ?1
                     ORDER BY order_key",
                )?
                .execute((id.0, copy.0))?;
            transaction.commit()?;
            // The copy is not a favourite.
            Ok(Page {
                id: copy,
                title,
                favourite: None,
                icon,
            })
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
                .prepare_cached(
                    "INSERT INTO page (id, title, edited_at, created_by) \
                     VALUES (?1, ?2, ?3, (SELECT id FROM person WHERE me = 1))",
                )?
                .execute((id.0, &title, now()))?;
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

impl Store {
    /// Returns the text of the first `count` blocks of the page, for a preview.
    pub(crate) fn preview_page(
        &self,
        id: PageId,
        count: usize,
    ) -> impl Future<Output = Result<Vec<String>>> + use<> {
        self.call(move |db: &mut Connection| {
            let lines = db
                .prepare_cached(
                    "SELECT text FROM block WHERE page_id = ?1 ORDER BY order_key LIMIT ?2",
                )?
                .query_map((id.0, count as i64), |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(lines)
        })
    }

    /// Returns the person who uses this Mac.
    pub(crate) fn load_me(&self) -> impl Future<Output = Result<Person>> + use<> {
        self.call(|db: &mut Connection| {
            let person = db
                .prepare_cached("SELECT id, name FROM person WHERE me = 1")?
                .query_row([], |row| {
                    Ok(Person {
                        id: PersonId(row.get(0)?),
                        name: row.get(1)?,
                    })
                })?;
            Ok(person)
        })
    }

    /// Gives the person who uses this Mac a new name.
    pub(crate) fn rename_me(&self, name: String) -> impl Future<Output = Result<()>> + use<> {
        self.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE person SET name = ?1 WHERE me = 1")?
                .execute([name])?;
            Ok(())
        })
    }

    /// Returns all the people, in the order of their names.
    pub(crate) fn list_people(&self) -> impl Future<Output = Result<Vec<Person>>> + use<> {
        self.call(|db: &mut Connection| {
            let people = db
                .prepare_cached("SELECT id, name FROM person ORDER BY name COLLATE NOCASE")?
                .query_map([], |row| {
                    Ok(Person {
                        id: PersonId(row.get(0)?),
                        name: row.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(people)
        })
    }
}

/// The time now, in milliseconds since 1970: the form of the times in the database.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// The order key of the block at `index` in a new page: 8 hexadecimal digits, from 1. Keys of
/// the same length sort as text in the same order as their numbers. A key for a new block
/// between two keys is longer: "00000001" < "000000018" < "00000002".
fn order_key(index: usize) -> String {
    format!("{:08x}", index + 1)
}

/// The time in a column of milliseconds since 1970, such as `favourite_at`. NULL gives `None`.
fn time(millis: Option<i64>) -> Option<SystemTime> {
    millis.map(|millis| UNIX_EPOCH + Duration::from_millis(millis as u64))
}
