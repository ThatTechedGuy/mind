//! What: the pages service: what the apps of Mind can do with pages, and the SQL of each call.
//! Why: the views see pages, not tables. The types of the public API hide the tables, thus the
//! tables can change and the apps do not.
//! How: each method sends one job to the database thread and returns a future at once. The
//! future does not borrow the service, thus a view can keep it in a background task. A job
//! that writes uses one transaction, thus a crash leaves all of the change or none of it.
//! `prepare_cached` parses each SQL text one time for the life of the connection. The search
//! is in `search`.

use std::time::SystemTime;

use mind_editor::{Block, BlockId, Document};
use rusqlite::{Connection, TransactionBehavior};
use uuid::Uuid;

use super::{
    order_keys::{LONGEST_KEY, key_between, order_key, renumber},
    query::{milliseconds, time},
};
use crate::{Database, Page, PageId, PageStats, Result};

/// The pages API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct PagesService {
    pub(super) db: Database,
}

impl PagesService {
    /// Makes the service of the pages in `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Returns all the pages that are not in the Trash, in the order that they were made.
    pub fn list(&self) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.db.call(|db: &mut Connection| {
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
                        favourite: row.get::<_, Option<i64>>(2)?.map(time),
                        icon: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(pages)
        })
    }

    /// Returns the page with this id and its blocks, in their order on the page, and keeps the
    /// time of this open for the lists of recent pages.
    pub fn open(&self, id: PageId) -> impl Future<Output = Result<(Page, Document)>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET opened_at = ?2 WHERE id = ?1")?
                .execute((id.0, now))?;
            // The jobs run one after the other on one connection, thus no write comes between
            // the two reads, and they need no transaction.
            let (title, favourite, icon) = db
                .prepare_cached("SELECT title, favourite_at, icon FROM page WHERE id = ?1")?
                .query_row([id.0], |row| {
                    Ok((
                        row.get(0)?,
                        row.get::<_, Option<i64>>(1)?.map(time),
                        row.get(2)?,
                    ))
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

    /// Gives the page a new title. An empty title is correct: the apps show "Untitled" for it.
    /// The database does the calls in the order that they come, thus the last title stays.
    pub fn rename(&self, id: PageId, title: &str) -> impl Future<Output = Result<()>> + use<> {
        let title = title.to_owned();
        self.db.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET title = ?2, edited_at = ?3 WHERE id = ?1")?
                .execute((id.0, &title, now()))?;
            Ok(())
        })
    }

    /// Saves the changes to the blocks of the page in one transaction, thus a crash keeps all
    /// of the batch or none of it. `changed` holds each block that is new or has new text, in
    /// the order of the page, with the block before it. `removed` holds the blocks that went.
    ///
    /// A new block gets an order key between the keys of the blocks around it, thus a new
    /// paragraph writes one row, and the other rows do not change.
    pub fn save_blocks(
        &self,
        id: PageId,
        changed: Vec<(BlockId, String, Option<BlockId>)>,
        removed: Vec<BlockId>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
            // The write lock at the start. A transaction that takes it at its first write
            // fails at once, with no wait, when another program, such as the `mind` command,
            // wrote after the transaction started to read.
            let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut long_key = false;
            {
                let mut delete = transaction.prepare_cached("DELETE FROM block WHERE id = ?1")?;
                for block in &removed {
                    delete.execute([block.uuid()])?;
                }
                let mut update =
                    transaction.prepare_cached("UPDATE block SET text = ?2 WHERE id = ?1")?;
                let mut key_of =
                    transaction.prepare_cached("SELECT order_key FROM block WHERE id = ?1")?;
                let mut next_key = transaction.prepare_cached(
                    "SELECT min(order_key) FROM block WHERE page_id = ?1 AND order_key > ?2",
                )?;
                let mut insert = transaction.prepare_cached(
                    "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, ?3, ?4)",
                )?;
                // The blocks come in the order of the page, thus the block before a new block
                // already has its row.
                for (block, text, after) in &changed {
                    if update.execute((block.uuid(), text))? > 0 {
                        continue;
                    }
                    let before: String = match after {
                        Some(after) => key_of.query_row([after.uuid()], |row| row.get(0))?,
                        None => String::new(),
                    };
                    let next: Option<String> =
                        next_key.query_row((id.0, &before), |row| row.get(0))?;
                    let key = key_between(&before, next.as_deref());
                    long_key |= key.len() > LONGEST_KEY;
                    insert.execute((block.uuid(), id.0, key, text))?;
                }
            }
            // Many new paragraphs at one place, such as Enter again and again in the middle of
            // a page, make each key a little longer. Then the page gets new short keys.
            if long_key {
                renumber(&transaction, id)?;
            }
            transaction
                .prepare_cached("UPDATE page SET edited_at = ?2 WHERE id = ?1")?
                .execute((id.0, now))?;
            transaction.commit()?;
            Ok(())
        })
    }

    /// Saves the blocks `ids` of `document`, the text of page `id`, in one transaction: each
    /// block that the document has gets its text, and each block that it does not have went.
    /// An app gives the ids of the blocks that its edits changed, made, or removed since the
    /// last save.
    pub fn save_changes(
        &self,
        id: PageId,
        document: &Document,
        ids: Vec<BlockId>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let blocks = document.blocks();
        let (mut changed, mut removed) = (Vec::new(), Vec::new());
        for block in ids {
            match document.index_of(block) {
                Some(index) => changed.push(index),
                None => removed.push(block),
            }
        }
        // `save_blocks` needs the order of the page, thus the block before a new block has its
        // row first.
        changed.sort_unstable();
        changed.dedup();
        let changed = changed
            .into_iter()
            .map(|index| {
                let before = index.checked_sub(1).map(|before| blocks[before].id());
                (blocks[index].id(), blocks[index].text().to_owned(), before)
            })
            .collect();
        self.save_blocks(id, changed, removed)
    }

    /// Gives the page a new icon, such as an emoji. `None` removes the icon: the apps show the
    /// page icon. The database does the calls in the order that they come, thus the last icon
    /// stays.
    pub fn set_icon(
        &self,
        id: PageId,
        icon: Option<&str>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let icon = icon.map(str::to_owned);
        self.db.call(move |db: &mut Connection| {
            db.prepare_cached("UPDATE page SET icon = ?2, edited_at = ?3 WHERE id = ?1")?
                .execute((id.0, &icon, now()))?;
            Ok(())
        })
    }

    /// Returns the time of the last change of the page, and the count of the words and the
    /// characters of its text.
    pub fn stats(&self, id: PageId) -> impl Future<Output = Result<PageStats>> + use<> {
        self.db.call(move |db: &mut Connection| {
            // Schema version 4 gave each page a time of the last change, thus it is never NULL.
            let edited = time(
                db.prepare_cached("SELECT edited_at FROM page WHERE id = ?1")?
                    .query_row([id.0], |row| row.get(0))?,
            );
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

    /// Moves the pages to the Trash, in one transaction. A page that is already there keeps
    /// its first time.
    pub fn trash(&self, ids: Vec<PageId>) -> impl Future<Output = Result<()>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
            let transaction = db.transaction()?;
            {
                let mut trash = transaction.prepare_cached(
                    "UPDATE page SET trashed_at = ?2 WHERE id = ?1 AND trashed_at IS NULL",
                )?;
                for id in ids {
                    trash.execute((id.0, now))?;
                }
            }
            transaction.commit()?;
            Ok(())
        })
    }

    /// Takes the pages out of the Trash, in one transaction, such as for Undo after a move to
    /// the Trash. They come back with their text, icon, and favourite.
    pub fn restore(&self, ids: Vec<PageId>) -> impl Future<Output = Result<()>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let transaction = db.transaction()?;
            {
                let mut restore = transaction
                    .prepare_cached("UPDATE page SET trashed_at = NULL WHERE id = ?1")?;
                for id in ids {
                    restore.execute([id.0])?;
                }
            }
            transaction.commit()?;
            Ok(())
        })
    }

    /// Adds the page to the favourites, or removes it from them. A page that is already a
    /// favourite keeps its first time.
    pub fn set_favourite(
        &self,
        id: PageId,
        favourite: bool,
    ) -> impl Future<Output = Result<()>> + use<> {
        let now = now();
        self.db.call(move |db: &mut Connection| {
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
    pub fn duplicate(&self, id: PageId) -> impl Future<Output = Result<Page>> + use<> {
        self.db.call(move |db: &mut Connection| {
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

    /// Makes a new empty page with no title, in one transaction, and returns it. Its id is the
    /// newest, thus it comes last in `list`.
    pub fn create(&self) -> impl Future<Output = Result<Page>> + use<> {
        let id = self.add("", Vec::new());
        async move {
            Ok(Page {
                id: id.await?,
                title: String::new(),
                favourite: None,
                icon: None,
            })
        }
    }

    /// Adds a page with this title and one paragraph for each string, in one transaction.
    /// An empty list gives one empty paragraph, because each page has at least one paragraph.
    /// Returns the id of the new page.
    pub fn add(
        &self,
        title: &str,
        mut paragraphs: Vec<String>,
    ) -> impl Future<Output = Result<PageId>> + use<> {
        let title = title.to_owned();
        if paragraphs.is_empty() {
            paragraphs.push(String::new());
        }
        self.db.call(move |db: &mut Connection| {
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

    /// Returns the text of the first `count` blocks of the page, for a preview.
    pub fn preview(
        &self,
        id: PageId,
        count: usize,
    ) -> impl Future<Output = Result<Vec<String>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let lines = db
                .prepare_cached(
                    "SELECT text FROM block WHERE page_id = ?1 ORDER BY order_key LIMIT ?2",
                )?
                .query_map((id.0, count as i64), |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(lines)
        })
    }
}

/// The time now, in milliseconds since 1970: the form of the times in the database.
fn now() -> i64 {
    milliseconds(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use crate::{Database, Page, PagesService};

    /// Enter 300 times at the end of a page, and 300 times in its middle, each in its own save,
    /// as a user writes: the paragraphs keep their order, and no order key gets long.
    #[test]
    fn paragraphs_added_one_by_one_keep_short_order_keys() {
        use mind_editor::{Block, BlockId};
        let folder = env::temp_dir().join(format!("mind-keys-{}", Uuid::now_v7()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("mind.db");
        let pages = PagesService::new(&Database::open(&path).unwrap());
        let id = block_on(pages.add("Long", vec!["first".into(), "last".into()])).unwrap();
        let (_, document) = block_on(pages.open(id)).unwrap();
        let mut blocks: Vec<Block> = document.blocks().to_vec();
        for step in 0..600 {
            // The first 300 go at the end, the next 300 each after the one before it, in front
            // of "last".
            let at = if step < 300 {
                blocks.len()
            } else {
                step - 300 + 1
            };
            let block = Block::new(BlockId::new(), format!("p{step}"));
            let before = blocks[at - 1].id();
            blocks.insert(at, block.clone());
            let changed = vec![(block.id(), block.text().to_owned(), Some(before))];
            block_on(pages.save_blocks(id, changed, Vec::new())).unwrap();
        }
        let (_, saved) = block_on(pages.open(id)).unwrap();
        assert_eq!(saved.blocks(), blocks.as_slice());
        let longest: i64 = rusqlite::Connection::open(&path)
            .unwrap()
            .query_row("SELECT max(length(order_key)) FROM block", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(longest <= 16, "an order key has {longest} digits");
        fs::remove_dir_all(folder).unwrap();
    }

    /// Undo after a move of two pages to the Trash brings back both, with their favourite,
    /// and leaves the third page as it was.
    #[test]
    fn restore_brings_back_the_pages_that_went_to_the_trash() {
        let folder = env::temp_dir().join(format!("mind-restore-{}", Uuid::now_v7()));
        fs::create_dir_all(&folder).unwrap();
        let pages = PagesService::new(&Database::open(folder.join("mind.db")).unwrap());
        let [a, b, _] = ["A", "B", "C"]
            .map(|title| block_on(pages.add(title, vec![format!("text of {title}")])).unwrap());
        block_on(pages.set_favourite(b, true)).unwrap();
        let titles = || -> Vec<String> {
            block_on(pages.list())
                .unwrap()
                .iter()
                .map(|page| page.title().to_owned())
                .collect()
        };

        block_on(pages.trash(vec![a, b])).unwrap();
        assert_eq!(titles(), ["C"]);

        block_on(pages.restore(vec![a, b])).unwrap();
        assert_eq!(titles(), ["A", "B", "C"]);
        let listed = block_on(pages.list()).unwrap();
        assert_eq!(Page::favourite_order(&listed), [b]);
        assert_eq!(block_on(pages.preview(a, 1)).unwrap(), ["text of A"]);
        fs::remove_dir_all(folder).unwrap();
    }
}
