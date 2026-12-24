//! What: This file is responsible for the load and the save of the blocks of a page. It handles the
//! text, styles, kind, values of the kind, file, depth, and order of each block.
//! Why: each block is one row, thus a change to one block writes one row, and a new block
//! between two blocks must not move the rows after it. The pages service has the other calls,
//! and this file keeps the rules of the block rows in one place.
//! How: `load` reads the rows in the order of their keys. `save_blocks` writes the blocks that
//! changed in one transaction, and gives a new block or a moved block an order key between the
//! keys of its neighbours, with room for the rest of its run of changed blocks. The other rows
//! keep their keys. When a key gets too long, `renumber` gives the page new keys.
//! `save_changes` makes the list of the changed blocks from a document and the ids that an app
//! changed.

use std::collections::HashSet;

use mind_editor::{Block, BlockId, Document, Spans};
use rusqlite::{Connection, OptionalExtension as _, Row};
use uuid::Uuid;

use super::{
    kind_data,
    styles::{decode, encode},
};
use crate::{
    PageId, PagesService, Result, history,
    pages::{
        rules::order_keys::{LONGEST_KEY, key_between, order_key},
        service::now,
    },
};

/// Reads the blocks of page `id`, in their order on the page.
pub(crate) fn load(db: &Connection, id: PageId) -> rusqlite::Result<Vec<Block>> {
    // The `UNIQUE (page_id, order_key)` index gives the rows in order, with no sort.
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM block WHERE page_id = ?1 ORDER BY order_key"
    ))?
    .query_map([id.0], read)?
    .collect()
}

/// The columns that `read` reads.
pub(crate) const COLUMNS: &str = "id, text, kind, depth, styles, data, asset";

/// Reads a block from a row of `COLUMNS`.
pub(crate) fn read(row: &Row<'_>) -> rusqlite::Result<Block> {
    let code: u8 = row.get(2)?;
    // Mind refuses a file of a newer schema, thus each code is known, and its values fit it. A
    // kind that does not is damage, and the open fails.
    let kind = kind_data::decode(code, row.get_ref(5)?.as_blob()?, row.get(6)?)
        .ok_or(rusqlite::Error::IntegralValueOutOfRange(2, code.into()))?;
    let text: String = row.get(1)?;
    let id = BlockId::from_uuid(row.get(0)?);
    // Damaged styles must not stop the note. The block opens as plain text, and the next save of it
    // writes new bytes.
    let spans = decode(row.get_ref(4)?.as_blob()?, &text).unwrap_or_else(|| {
        eprintln!("mind: the styles of block {id:?} are damaged, so it shows plain text");
        Spans::default()
    });
    Ok(Block::new(id, text)
        .with_spans(spans)
        .with_kind(kind, row.get(3)?))
}

impl PagesService {
    /// Saves the changes to the blocks of the page in one transaction, thus a crash keeps all
    /// of the batch or none of it. `changed` holds each block that is new or changed, in the
    /// order of the page, with the id of the block before it. `removed` holds the blocks that
    /// went.
    ///
    /// A new block, and a block that is not after its block before, gets an order key between
    /// the keys of the blocks around it. Thus a new paragraph or a moved block writes one row,
    /// and the other rows do not change.
    pub fn save_blocks(
        &self,
        id: PageId,
        changed: Vec<(Block, Option<BlockId>)>,
        removed: Vec<BlockId>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let (now, author) = (now(), self.db.author());
        self.db.write(move |db: &Connection| {
            // A page that was deleted for ever has no place for its last text.
            if history::before_change(db, id, author.as_deref(), now)? {
                write(db, id, &changed, &removed, now)?;
            }
            Ok(())
        })
    }

    /// Saves the blocks `ids` of `document`, the text of page `id`, in one transaction: each
    /// block that the document has gets its text, styles, kind, and depth, and each block that it
    /// does not have went. An app gives the ids of the blocks that its edits changed, made, or
    /// removed since the last save.
    pub fn save_changes(
        &self,
        id: PageId,
        document: &Document,
        ids: Vec<BlockId>,
    ) -> impl Future<Output = Result<()>> + use<> {
        let blocks = document.blocks();
        // One pass over the page, not one search for each id: an indent of a long page
        // changes thousands of blocks. The pass gives the order of the page, which
        // `save_blocks` needs, thus the block before a new block has its row first.
        let mut ids: HashSet<BlockId> = ids.into_iter().collect();
        let changed = blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| ids.remove(&block.id()))
            .map(|(index, block)| {
                let before = index.checked_sub(1).map(|before| blocks[before].id());
                (block.clone(), before)
            })
            .collect();
        // The ids that the page does not have went.
        let removed = ids.into_iter().collect();
        self.save_blocks(id, changed, removed)
    }
}

/// Writes the blocks of `save_blocks` to page `id`, at the time `now`. The caller has the transaction.
pub(crate) fn write(
    transaction: &Connection,
    id: PageId,
    changed: &[(Block, Option<BlockId>)],
    removed: &[BlockId],
    now: i64,
) -> rusqlite::Result<()> {
    let mut long_key = false;
    {
        let mut delete = transaction.prepare_cached("DELETE FROM block WHERE id = ?1")?;
        for block in removed {
            delete.execute([block.uuid()])?;
        }
        let mut update = transaction.prepare_cached(
            "UPDATE block SET kind = ?2, depth = ?3, styles = ?4, data = ?5, asset = ?6 \
             WHERE id = ?1",
        )?;
        // The search index changes for each row where the statement sets the text,
        // also to the same text. An indent or a move of many blocks keeps their text,
        // thus the text goes in only when it changed.
        let mut update_text = transaction
            .prepare_cached("UPDATE block SET text = ?2 WHERE id = ?1 AND text IS NOT ?2")?;
        let mut key_of = transaction.prepare_cached("SELECT order_key FROM block WHERE id = ?1")?;
        let mut next_row = transaction.prepare_cached(
            "SELECT order_key, id FROM block WHERE page_id = ?1 AND order_key > ?2 \
             ORDER BY order_key LIMIT 1",
        )?;
        let mut move_row = transaction.prepare_cached(
            "UPDATE block SET order_key = ?2, kind = ?3, depth = ?4, styles = ?5, \
             data = ?6, asset = ?7 WHERE id = ?1",
        )?;
        let mut insert = transaction.prepare_cached(
            "INSERT INTO block \
             (id, page_id, order_key, text, kind, depth, styles, data, asset) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        // The key of the last block that the loop saved. Blocks that change together,
        // such as an indent of many blocks, come one after the other, thus the loop
        // does not read the key of the block before each one.
        let mut last: Option<(BlockId, String)> = None;
        // The number of blocks from each block to the end of its run: the blocks after
        // it, each after the one before it. A moved block leaves room in the gap for
        // the rest of its run, thus the keys of a sorted table do not get longer.
        let mut runs = vec![1; changed.len()];
        for index in (1..changed.len()).rev() {
            if changed[index].1 == Some(changed[index - 1].0.id()) {
                runs[index - 1] = runs[index] + 1;
            }
        }
        // The blocks come in the order of the page, thus the block before a block
        // already has its row at its place.
        for ((block, after), run) in changed.iter().zip(runs) {
            let (uuid, text) = (block.id().uuid(), block.text());
            let (kind, depth) = (block.kind().code(), block.depth());
            let styles = encode(block.spans());
            let data = kind_data::encode(block.kind());
            let asset = kind_data::asset(block.kind());
            let before: String = match (after, last.take()) {
                (None, _) => String::new(),
                (Some(after), Some((id, key))) if id == *after => key,
                (Some(after), _) => key_of.query_row([after.uuid()], |row| row.get(0))?,
            };
            let next: Option<(String, Uuid)> = next_row
                .query_row((id.0, &before), |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            // The row after the block before is the row of the block: it is at its
            // place, and keeps its key.
            let key = match next {
                Some((key, next)) if next == uuid => {
                    update.execute((uuid, kind, depth, &styles, &data, asset))?;
                    update_text.execute((uuid, text))?;
                    key
                }
                // A new block, or a block that moved, gets a key between the keys of
                // its neighbours. The other rows keep their keys.
                next => {
                    let next = next.map(|(key, _)| key);
                    let key = key_between(&before, next.as_deref(), run);
                    long_key |= key.len() > LONGEST_KEY;
                    let values = (uuid, &key, kind, depth, &styles, &data, asset);
                    if move_row.execute(values)? == 0 {
                        insert.execute((
                            uuid, id.0, &key, text, kind, depth, &styles, &data, asset,
                        ))?;
                    } else {
                        update_text.execute((uuid, text))?;
                    }
                    key
                }
            };
            last = Some((block.id(), key));
        }
    }
    // Many new paragraphs at one place, such as Enter again and again in the middle of
    // a page, make each key a little longer. Then the page gets new short keys.
    if long_key {
        renumber(transaction, id)?;
    }
    transaction
        .prepare_cached("UPDATE page SET edited_at = ?2 WHERE id = ?1")?
        .execute((id.0, now))?;
    Ok(())
}

/// Gives page `id` the text of `document`, at the time `now`. A block that both have keeps its row. The
/// caller has the transaction, and calls `history::before_change` first.
pub(crate) fn replace(
    db: &Connection,
    id: PageId,
    document: &Document,
    now: i64,
) -> rusqlite::Result<()> {
    let kept: HashSet<BlockId> = document.blocks().iter().map(Block::id).collect();
    let mut removed: Vec<BlockId> = load(db, id)?.iter().map(Block::id).collect();
    removed.retain(|id| !kept.contains(id));
    let mut before = None;
    let blocks = document.blocks().iter();
    let changed: Vec<_> = blocks
        .map(|block| (block.clone(), before.replace(block.id())))
        .collect();
    write(db, id, &changed, &removed, now)
}

/// Gives the blocks of page `id` the keys of a new page, `order_key(0)` and on, in their order.
/// The keys are unique in a page, thus the blocks first get keys that start with "z", after all
/// the hexadecimal keys, and then their new keys.
fn renumber(db: &Connection, id: PageId) -> rusqlite::Result<()> {
    db.prepare_cached("UPDATE block SET order_key = 'z' || order_key WHERE page_id = ?1")?
        .execute([id.0])?;
    let ids = db
        .prepare_cached("SELECT id FROM block WHERE page_id = ?1 ORDER BY order_key")?
        .query_map([id.0], |row| row.get::<_, Uuid>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut update = db.prepare_cached("UPDATE block SET order_key = ?2 WHERE id = ?1")?;
    for (index, block) in ids.into_iter().enumerate() {
        update.execute((block, order_key(index)))?;
    }
    Ok(())
}
