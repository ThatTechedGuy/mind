//! What: This file is responsible for the pages service. The service gives the apps of Mind what
//! they can do with pages. It holds the SQL of each call.
//! Why: the views see pages, not tables. The types of the public API hide the tables, thus the
//! tables can change and the apps do not.
//! How: each method sends one job to the database thread and returns a future at once. The
//! future does not borrow the service, thus a view can keep it in a background task. A job
//! that writes uses one transaction, thus a crash leaves all of the change or none of it.
//! `prepare_cached` parses each SQL text one time for the life of the connection. The search
//! is in `storage/search`, the load and the save of the blocks are in `storage/blocks.rs`, the
//! links between the pages are in `storage/links.rs`, the tree and the favourites are in
//! `storage/tree.rs`, and the Trash is in `storage/trash.rs`. `insert_page`, `copy_page`, and
//! `write_title` are also for the databases, whose rows are pages.

use std::{sync::Arc, time::SystemTime};

use mind_editor::Document;
use rusqlite::Connection;
use unicode_segmentation::UnicodeSegmentation as _;
use uuid::Uuid;

use super::{
    model::{milliseconds, time},
    rules::order_keys::order_key,
    storage::{
        blocks::{self, load},
        page_row::{COLUMNS, read},
        tree::{last_tree_key, list, places_after, write_places},
    },
};
use crate::{
    Database, Error, Page, PageCopy, PageId, PagePlace, PageStats, Result, databases::copy_fields,
    history,
};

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
        self.db.call(|db: &mut Connection| Ok(list(db)?))
    }

    /// Returns the page with this id and its blocks, in their order on the page, and keeps the
    /// time of this open for the lists of recent pages.
    pub fn open(&self, id: PageId) -> impl Future<Output = Result<(Page, Document)>> + use<> {
        // The lists of recent pages are those of the user, not of an assistant.
        let opened = self.db.author().is_none().then(now);
        self.db.call(move |db: &mut Connection| {
            if let Some(now) = opened {
                db.prepare_cached("UPDATE page SET opened_at = ?2 WHERE id = ?1")?
                    .execute((id.0, now))?;
            }
            // The jobs run one after the other on one connection, thus no write comes between
            // the two reads, and they need no transaction.
            let page = db
                .prepare_cached(&format!("SELECT {COLUMNS} FROM page WHERE id = ?1"))?
                .query_row([id.0], read)?;
            Ok((page, Document::new(load(db, id)?)))
        })
    }

    /// Gives the page a new title. An empty title is correct: the apps show "Untitled" for it.
    /// The database does the calls in the order that they come, thus the last title stays. The
    /// links to the page keep the old title until `update_links`, thus an app can rename at each
    /// key.
    pub fn rename(&self, id: PageId, title: &str) -> impl Future<Output = Result<()>> + use<> {
        let (title, author) = (title.to_owned(), self.db.author());
        self.db
            .write(move |db: &Connection| Ok(write_title(db, id, &title, author.as_deref())?))
    }

    /// As `rename`, but it fails with `Error::Changed` when the title is not `known` now.
    pub fn rename_known(
        &self,
        id: PageId,
        known: &str,
        title: &str,
    ) -> impl Future<Output = Result<()>> + use<> {
        let (known, title, author) = (known.to_owned(), title.to_owned(), self.db.author());
        self.db.write(move |db: &Connection| {
            check_title(db, id, &known)?;
            Ok(write_title(db, id, &title, author.as_deref())?)
        })
    }

    /// Gives the page a new icon: one emoji, or the name of a line icon of the apps. `None` removes the
    /// icon: the apps show the page icon. The database does the calls in the order that they come, thus the
    /// last icon stays.
    pub fn set_icon(
        &self,
        id: PageId,
        icon: Option<&str>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let icon = icon.map(str::to_owned);
        self.db.write(move |db: &Connection| {
            if icon.as_deref().is_some_and(|icon| !is_icon(icon)) {
                return Err(Error::NotAnIcon);
            }
            db.prepare_cached("UPDATE page SET icon = ?2, edited_at = ?3 WHERE id = ?1")?
                .execute((id.0, &icon, now()))?;
            Ok(())
        })
    }

    /// Returns the time of the last change of the page. It reads one row, thus it is fast for a
    /// long page, which `stats` is not.
    pub fn edited(&self, id: PageId) -> impl Future<Output = Result<SystemTime>> + use<> {
        self.db.call(move |db: &mut Connection| {
            Ok(time(
                db.prepare_cached("SELECT edited_at FROM page WHERE id = ?1")?
                    .query_row([id.0], |row| row.get(0))?,
            ))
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

    /// Makes a copy of the page and of all its blocks, in one transaction, and returns the copy.
    /// The blocks keep their order and get new ids. A title that is not empty gets " (1)". The
    /// copy keeps the icon, as in Notion, and goes next to the page, inside the same parent. It has
    /// no pages inside. A copy of a row of a database keeps its values, and a copy of a database
    /// has its fields, its views, and copies of its rows.
    ///
    /// When the keys leave no room for the copy, the pages after it get new keys. Then `moved` has
    /// their new places, for `PageTree::set_places`.
    pub fn duplicate(&self, id: PageId) -> impl Future<Output = Result<PageCopy>> + use<> {
        let author = self.db.author();
        self.db.write(move |db: &Connection| {
            let copy = PageId(Uuid::now_v7());
            let mut moved = places_after(db, id, copy)?;
            let place = moved.remove(0);
            write_places(db, &moved)?;
            let title: String = db
                .prepare_cached("SELECT title FROM page WHERE id = ?1")?
                .query_row([id.0], |row| row.get(0))?;
            // The copy of "Plans" is "Plans (1)". An empty title stays empty, thus the copy
            // also shows "Untitled".
            let title = match title.as_str() {
                "" => title,
                _ => format!("{title} (1)"),
            };
            let page = copy_page(db, id, &title, place)?;
            let (rows, values) = copy_fields(db, id, page.id)?;
            for page in rows.iter().chain([&page]) {
                history::made(db, page.id, author.as_deref())?;
            }
            Ok(PageCopy {
                page,
                rows,
                moved,
                values,
            })
        })
    }

    /// Makes a new empty page with no title at the end of the pages inside `parent`, or at the end
    /// of the top level for `None`, in one transaction, and returns it. Its id is the newest,
    /// thus it comes last in `list`.
    pub fn create(&self, parent: Option<PageId>) -> impl Future<Output = Result<Page>> + use<> {
        let author = self.db.author();
        self.db.write(move |db: &Connection| {
            insert(db, String::new(), &[String::new()], parent, author)
        })
    }

    /// Makes a page with the title `title` and the text `text` at the end of the pages inside `parent`, or
    /// at the end of the top level for `None`, in one transaction.
    pub fn add_text(
        &self,
        title: &str,
        text: Document,
        parent: Option<PageId>,
    ) -> impl Future<Output = Result<Page>> + use<> {
        let (title, author) = (title.to_owned(), self.db.author());
        self.db.write(move |db: &Connection| {
            let page = insert(db, title, &[], parent, author)?;
            blocks::replace(db, page.id, &text, now())?;
            Ok(page)
        })
    }

    /// Adds a page with this title and one paragraph for each string at the end of the top level,
    /// in one transaction. An empty list gives one empty paragraph, because each page has at least
    /// one paragraph. Returns the id of the new page.
    pub fn add(
        &self,
        title: &str,
        mut paragraphs: Vec<String>,
    ) -> impl Future<Output = Result<PageId>> + use<> {
        let (title, author) = (title.to_owned(), self.db.author());
        if paragraphs.is_empty() {
            paragraphs.push(String::new());
        }
        self.db
            .write(move |db: &Connection| Ok(insert(db, title, &paragraphs, None, author)?.id))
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

/// Gives the page `id` the title `title`, as a change of `author`. The links to it keep the old title
/// until `update_links`. The caller has the transaction.
pub(crate) fn write_title(
    db: &Connection,
    id: PageId,
    title: &str,
    author: Option<&str>,
) -> rusqlite::Result<()> {
    history::before_change(db, id, author, now())?;
    // The right sides are the values from before the update, also `title`.
    db.prepare_cached(
        "UPDATE page SET title = ?2, edited_at = ?3, \
         links_title = coalesce(links_title, title) WHERE id = ?1",
    )?
    .execute((id.0, title, now()))?;
    Ok(())
}

/// Fails when the title of page `id` is not `known`.
pub(crate) fn check_title(db: &Connection, id: PageId, known: &str) -> Result<()> {
    let is_same = db
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM page WHERE id = ?1 AND title = ?2)")?
        .query_row((id.0, known), |row| row.get(0))?;
    if is_same { Ok(()) } else { Err(Error::Changed) }
}

/// Adds a page at the end of the pages inside `parent`, with one block for each of `paragraphs`.
/// The caller has the transaction.
fn insert(
    db: &Connection,
    title: String,
    paragraphs: &[String],
    parent: Option<PageId>,
    author: Option<Arc<str>>,
) -> Result<Page> {
    let page = insert_page(db, PageId(Uuid::now_v7()), title, paragraphs, parent, false)?;
    history::made(db, page.id, author.as_deref())?;
    Ok(page)
}

/// Adds a page of the person who uses this Mac at the end of the pages inside `parent`, with one
/// block for each of `paragraphs`. The caller has the transaction.
pub(crate) fn insert_page(
    db: &Connection,
    id: PageId,
    title: String,
    paragraphs: &[String],
    parent: Option<PageId>,
    is_database: bool,
) -> rusqlite::Result<Page> {
    let tree_key = last_tree_key(db, parent)?;
    db.prepare_cached(
        "INSERT INTO page (id, title, edited_at, created_by, parent_id, tree_key, is_database) \
         VALUES (?1, ?2, ?3, (SELECT id FROM person WHERE me = 1), ?4, ?5, ?6)",
    )?
    .execute((
        id.0,
        &title,
        now(),
        parent.map(|parent| parent.0),
        &tree_key,
        is_database,
    ))?;
    let mut insert = db.prepare_cached(
        "INSERT INTO block (id, page_id, order_key, text) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (index, text) in paragraphs.iter().enumerate() {
        insert.execute((Uuid::now_v7(), id.0, order_key(index), text))?;
    }
    Ok(Page {
        id,
        title,
        icon: None,
        favourite: None,
        parent,
        tree_key,
        is_database,
    })
}

/// Copies the page `id` with its blocks to a new page with the title `title` at `place`, and returns
/// the copy, which is not a favourite. The caller has the transaction.
pub(crate) fn copy_page(
    db: &Connection,
    id: PageId,
    title: &str,
    place: PagePlace,
) -> rusqlite::Result<Page> {
    let PagePlace {
        id: copy,
        parent,
        tree_key,
    } = place;
    // The copy is a new page, thus its time of the last change is now, and the person who uses
    // this Mac made it.
    let page = db
        .prepare_cached(&format!(
            "INSERT INTO page \
             (id, title, icon, edited_at, created_by, parent_id, tree_key, is_database) \
             SELECT ?2, ?3, icon, ?4, (SELECT id FROM person WHERE me = 1), ?5, ?6, is_database \
             FROM page WHERE id = ?1 \
             RETURNING {COLUMNS}"
        ))?
        .query_row(
            (
                id.0,
                copy.0,
                title,
                now(),
                parent.map(|parent| parent.0),
                &tree_key,
            ),
            read,
        )?;
    // One statement copies all the blocks inside SQLite, thus a page of 10,000 blocks does not go
    // through Rust one block at a time. The copy keeps the order keys, the styles, the kinds with
    // their values and files, and the depths. The copy uses the same files, thus a picture is not
    // saved two times.
    db.prepare_cached(
        "INSERT INTO block \
         (id, page_id, order_key, text, kind, depth, styles, data, asset)
         SELECT uuid_v7(), ?2, order_key, text, kind, depth, styles, data, asset \
         FROM block
         WHERE page_id = ?1 ORDER BY order_key",
    )?
    .execute((id.0, copy.0))?;
    Ok(page)
}

/// Whether `icon` is one emoji, or the name of a line icon, such as `icon:rocket`. A longer text would push the
/// title away in each list.
fn is_icon(icon: &str) -> bool {
    match icon.strip_prefix("icon:") {
        Some(name) => {
            (1..=40).contains(&name.len())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        }
        None => icon.graphemes(true).count() == 1 && !icon.trim().is_empty(),
    }
}

/// The time now, in milliseconds since 1970: the form of the times in the database.
pub(crate) fn now() -> i64 {
    milliseconds(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use mind_editor::Op;

    use crate::{Database, PagesService};

    /// Enter 300 times at the end of a page, and 300 times in its middle, each in its own save,
    /// as a user writes. Then 300 drags of random blocks to random places and depths, in saves
    /// of one to three drags. The blocks keep their order and depths, and no order key gets
    /// long.
    #[test]
    fn added_and_moved_blocks_keep_their_order_and_short_keys() {
        use mind_editor::{Block, BlockId, Document, outline};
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
            let changed = vec![(block.clone(), Some(before))];
            block_on(pages.save_blocks(id, changed, Vec::new())).unwrap();
        }
        let (_, saved) = block_on(pages.open(id)).unwrap();
        assert_eq!(saved.blocks(), blocks.as_slice());
        let mut document = Document::new(blocks);
        let mut seed = 7_u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..150 {
            let mut moved = Vec::new();
            for _ in 0..=below(3) {
                let len = document.blocks().len();
                let (index, at) = (below(len), below(len + 1));
                let blocks = outline::with_children(&document, index);
                let Some(depths) = outline::drop_depths(&document, blocks.clone(), at) else {
                    continue;
                };
                let depth = depths.start() + below(2) as u8;
                if let Some(op) = outline::move_to(&document, blocks, at, depth) {
                    let Op::MoveBlocks { count, .. } = op else {
                        unreachable!("a drag is a move")
                    };
                    let at = document.apply(&op);
                    moved.extend(document.blocks()[at..at + count].iter().map(Block::id));
                }
            }
            block_on(pages.save_changes(id, &document, moved)).unwrap();
        }
        let (_, saved) = block_on(pages.open(id)).unwrap();
        assert_eq!(saved, document);
        let longest: i64 = rusqlite::Connection::open(&path)
            .unwrap()
            .query_row("SELECT max(length(order_key)) FROM block", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(longest <= 16, "an order key has {longest} digits");
        fs::remove_dir_all(folder).unwrap();
    }

    /// A block with damaged styles opens as plain text, and the other blocks keep their styles.
    #[test]
    fn a_damaged_style_does_not_stop_the_note() {
        let folder = env::temp_dir().join(format!("mind-damage-{}", Uuid::now_v7()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("mind.db");
        let pages = PagesService::new(&Database::open(&path).unwrap());
        let id = block_on(pages.add("Damage", vec!["abc".into(), "def".into()])).unwrap();
        // A span of 9 bytes on a text of 3 bytes. The trigger of the links needs a function that
        // this connection does not have.
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "DROP TRIGGER link_update; \
                 UPDATE block SET styles = x'00090000000000' WHERE text = 'abc'",
            )
            .unwrap();
        let (_, document) = block_on(pages.open(id)).unwrap();
        let texts: Vec<_> = document.blocks().iter().map(|block| block.text()).collect();
        assert_eq!(texts, ["abc", "def"]);
        assert!(document.blocks()[0].spans().is_empty());
        fs::remove_dir_all(folder).unwrap();
    }
}
