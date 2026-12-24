//! What: This file is responsible for the SQL that makes the versions of the pages, and that reads
//! one.
//! Why: a save must stay fast, thus it must not copy the page. But the text from before a change must
//! not get lost.
//! How: each page has one version for its text of now, which has only times and an author. Each change
//! calls `before_change` first. While the changes are close together and have one author, this only
//! writes the time. Else the version ends: SQLite copies the blocks of the page to it in one statement,
//! before the change, and a new version starts. Thus a page of 10,000 blocks costs one copy for each
//! `SPAN` of work, on the database thread.
//!
//! A new text of a link after a rename is no change of the user. It does not come here, thus it makes
//! no version.

use mind_editor::{Document, Rename, page_links};
use rusqlite::{Connection, OptionalExtension as _};
use uuid::Uuid;

use super::{VersionId, thinning::too_many};
use crate::{PageId, pages::storage::blocks};

/// The time from the first change of a version to its end, in milliseconds. The changes in this time
/// are one version, as in Notion.
const SPAN: i64 = 10 * 60 * 1000;

/// Prepares the history of page `page` for a change by `author` at `now`. The caller has the
/// transaction, and changes the page after this. Returns false when the page is not in the database.
pub(crate) fn before_change(
    db: &Connection,
    page: PageId,
    author: Option<&str>,
    now: i64,
) -> rusqlite::Result<bool> {
    type Found = (i64, Option<Uuid>, Option<i64>, Option<String>);
    let found: Option<Found> = db
        .prepare_cached(
            "SELECT page.edited_at, version.id, version.started_at, version.author \
             FROM page LEFT JOIN page_version AS version \
             ON version.page_id = page.id AND version.title IS NULL WHERE page.id = ?1",
        )?
        .query_row([page.0], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()?;
    let Some((edited, version, started, by)) = found else {
        return Ok(false);
    };
    match version.zip(started) {
        // A clock that went back also ends the version.
        Some((version, started))
            if by.as_deref() == author && (started..started + SPAN).contains(&now) =>
        {
            db.prepare_cached("UPDATE page_version SET edited_at = ?2 WHERE id = ?1")?
                .execute((version, now))?;
            return Ok(true);
        }
        Some(_) => {}
        // The page has no version yet: it is new, or an older Mind made it. An empty page is no
        // version to go back to.
        None if is_empty(db, page)? => {}
        None => start(db, page, None, edited)?,
    }
    end(db, page)?;
    start(db, page, author, now)?;
    thin(db, page, now)?;
    Ok(true)
}

/// The author of the version of another device that a merge of sync keeps.
pub const OTHER_DEVICE: &str = "Another device";

/// Keeps two versions of page `page` before a merge of sync at `now`: the version of this device, with
/// `title` and the text `mine`, and the version of another device, with `their_title` and the text `theirs`.
/// The version of the text of now ends with the text of this device, and a new one starts for the merged
/// text. Returns the id of the version of the other device. The caller has the transaction.
pub(crate) fn keep_both(
    db: &Connection,
    page: PageId,
    (title, mine): (&str, &Document),
    (their_title, theirs): (&str, &Document),
    now: i64,
) -> rusqlite::Result<VersionId> {
    let ended: Option<Uuid> = db
        .prepare_cached(
            "UPDATE page_version SET title = ?2 WHERE page_id = ?1 AND title IS NULL RETURNING id",
        )?
        .query_row((page.0, title), |row| row.get(0))
        .optional()?;
    let mut keep = db.prepare_cached(
        "INSERT INTO page_version (id, page_id, started_at, edited_at, author, title) \
         VALUES (?1, ?2, ?3, ?3, ?4, ?5)",
    )?;
    let own = match ended {
        Some(id) => id,
        None => {
            let id = Uuid::now_v7();
            keep.execute((id, page.0, now, None::<&str>, title))?;
            id
        }
    };
    // shortcut: the two versions have no titles of their links, thus a link whose page has a new name shows
    // the old name after a restore; keep them if users restore such versions often.
    blocks::keep(db, own, mine)?;
    let other = Uuid::now_v7();
    keep.execute((other, page.0, now, OTHER_DEVICE, their_title))?;
    blocks::keep(db, other, theirs)?;
    start(db, page, None, now)?;
    thin(db, page, now)?;
    Ok(VersionId(other))
}

/// Keeps that `author` made the page `page`. The user makes most pages, thus their pages cost no row
/// before the first change.
pub(crate) fn made(db: &Connection, page: PageId, author: Option<&str>) -> rusqlite::Result<()> {
    match author {
        Some(_) => start(db, page, author, crate::pages::service::now()),
        None => Ok(()),
    }
}

/// Whether the page has no title and no text, as a new page.
fn is_empty(db: &Connection, page: PageId) -> rusqlite::Result<bool> {
    db.prepare_cached(
        "SELECT title = '' AND NOT EXISTS \
         (SELECT 1 FROM block WHERE page_id = page.id AND (text <> '' OR kind <> 0)) \
         FROM page WHERE id = ?1",
    )?
    .query_row([page.0], |row| row.get(0))
}

/// Starts the version of the text of now, by `author` at `time`. The page must have none.
pub(super) fn start(
    db: &Connection,
    page: PageId,
    author: Option<&str>,
    time: i64,
) -> rusqlite::Result<()> {
    db.prepare_cached(
        "INSERT INTO page_version (id, page_id, started_at, edited_at, author) \
         VALUES (?1, ?2, ?3, ?3, ?4)",
    )?
    .execute((Uuid::now_v7(), page.0, time, author))?;
    Ok(())
}

/// Ends the version of the text of now, if there is one: it gets a copy of the title and the blocks.
pub(super) fn end(db: &Connection, page: PageId) -> rusqlite::Result<()> {
    let version: Option<Uuid> = db
        .prepare_cached(
            "UPDATE page_version SET title = (SELECT title FROM page WHERE id = page_id) \
             WHERE page_id = ?1 AND title IS NULL RETURNING id",
        )?
        .query_row([page.0], |row| row.get(0))
        .optional()?;
    let Some(version) = version else {
        return Ok(());
    };
    // shortcut: each version has a copy of all the blocks, thus 100 versions of a page of 10,000
    // blocks take about 200 MB. Keep only the blocks that differ from the next version if users have
    // such pages and change them each day.
    db.prepare_cached(
        "INSERT INTO version_block \
         (version_id, block_id, order_key, text, kind, depth, styles, data, asset) \
         SELECT ?1, id, order_key, text, kind, depth, styles, data, asset \
         FROM block WHERE page_id = ?2",
    )?
    .execute((version, page.0))?;
    // After a rename, the links show the old title until `update_links`.
    db.prepare_cached(
        "INSERT INTO version_link (version_id, page_id, title) \
         SELECT DISTINCT ?1, page.id, coalesce(page.links_title, page.title) \
         FROM block JOIN link ON link.block_id = block.id JOIN page ON page.id = link.page_id \
         WHERE block.page_id = ?2",
    )?
    .execute((version, page.0))?;
    Ok(())
}

/// Removes the old versions of page `page` that are too many at `now`.
// shortcut: this runs only when the page changes, thus a page that no one changes again keeps the
// versions of its last days, 144 for each day at most. Run it for all the pages at the start if a
// database gets large from them.
pub(super) fn thin(db: &Connection, page: PageId, now: i64) -> rusqlite::Result<()> {
    let versions: Vec<(Uuid, i64)> = db
        .prepare_cached(
            "SELECT id, edited_at FROM page_version WHERE page_id = ?1 AND title IS NOT NULL \
             ORDER BY edited_at DESC, id DESC",
        )?
        .query_map([page.0], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let times: Vec<i64> = versions.iter().map(|(_, time)| *time).collect();
    let mut remove = db.prepare_cached("DELETE FROM page_version WHERE id = ?1")?;
    for index in too_many(&times, now) {
        remove.execute([versions[index].0])?;
    }
    Ok(())
}

/// Reads the title and the blocks of the old version `version`. A link that showed the title of its
/// page shows the title that the page has now.
pub(super) fn read(db: &Connection, version: VersionId) -> rusqlite::Result<(String, Document)> {
    let title = db
        .prepare_cached("SELECT title FROM page_version WHERE id = ?1 AND title IS NOT NULL")?
        .query_row([version.0], |row| row.get(0))?;
    // The columns of `blocks::COLUMNS`, with the name of the id here.
    let blocks = db
        .prepare_cached(
            "SELECT block_id, text, kind, depth, styles, data, asset FROM version_block \
             WHERE version_id = ?1 ORDER BY order_key",
        )?
        .query_map([version.0], blocks::read)?
        .collect::<rusqlite::Result<_>>()?;
    let mut document = Document::new(blocks);
    let renames = db
        .prepare_cached(
            "SELECT page.id, version_link.title, page.title \
             FROM version_link JOIN page ON page.id = version_link.page_id \
             WHERE version_id = ?1 AND version_link.title <> page.title",
        )?
        .query_map([version.0], |row| {
            Ok(Rename {
                page: row.get(0)?,
                from: row.get(1)?,
                to: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for rename in &renames {
        for op in page_links::rename(&document, rename) {
            document.apply(&op);
        }
    }
    Ok((title, document))
}
