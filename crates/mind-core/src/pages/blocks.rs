//! What: the load and the save of the blocks of a page: their text, kind, depth, and order.
//! Why: each block is one row, thus a change to one block writes one row, and a new block
//! between two blocks must not move the rows after it. The pages service has the other calls,
//! and this file keeps the rules of the block rows in one place.
//! How: `load` reads the rows in the order of their keys. `save_blocks` writes the blocks that
//! changed in one transaction, and gives a new block an order key between the keys of its
//! neighbours. `save_changes` makes that list from a document and the ids that an app changed.

use mind_editor::{Block, BlockId, BlockKind, Document};
use rusqlite::{Connection, TransactionBehavior};

use super::{
    order_keys::{LONGEST_KEY, key_between, renumber},
    service::now,
};
use crate::{PageId, PagesService, Result};

/// Reads the blocks of page `id`, in their order on the page.
pub(super) fn load(db: &Connection, id: PageId) -> rusqlite::Result<Vec<Block>> {
    // The `UNIQUE (page_id, order_key)` index gives the rows in order, with no sort.
    db.prepare_cached(
        "SELECT id, text, kind, depth FROM block WHERE page_id = ?1 ORDER BY order_key",
    )?
    .query_map([id.0], |row| {
        let code: u8 = row.get(2)?;
        // Mind refuses a file of a newer schema, thus each code is known. A code that is not
        // is damage, and the open fails.
        let kind = BlockKind::from_code(code)
            .ok_or(rusqlite::Error::IntegralValueOutOfRange(2, code.into()))?;
        Ok(Block::new(BlockId::from_uuid(row.get(0)?), row.get(1)?).with_kind(kind, row.get(3)?))
    })?
    .collect()
}

impl PagesService {
    /// Saves the changes to the blocks of the page in one transaction, thus a crash keeps all
    /// of the batch or none of it. `changed` holds each block that is new or changed, in the
    /// order of the page, with the id of the block before it. `removed` holds the blocks that
    /// went.
    ///
    /// A new block gets an order key between the keys of the blocks around it, thus a new
    /// paragraph writes one row, and the other rows do not change.
    pub fn save_blocks(
        &self,
        id: PageId,
        changed: Vec<(Block, Option<BlockId>)>,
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
                let mut update = transaction.prepare_cached(
                    "UPDATE block SET text = ?2, kind = ?3, depth = ?4 WHERE id = ?1",
                )?;
                let mut key_of =
                    transaction.prepare_cached("SELECT order_key FROM block WHERE id = ?1")?;
                let mut next_key = transaction.prepare_cached(
                    "SELECT min(order_key) FROM block WHERE page_id = ?1 AND order_key > ?2",
                )?;
                let mut insert = transaction.prepare_cached(
                    "INSERT INTO block (id, page_id, order_key, text, kind, depth) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )?;
                // The blocks come in the order of the page, thus the block before a new block
                // already has its row.
                for (block, after) in &changed {
                    let (uuid, text) = (block.id().uuid(), block.text());
                    let (kind, depth) = (block.kind().code(), block.depth());
                    if update.execute((uuid, text, kind, depth))? > 0 {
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
                    insert.execute((uuid, id.0, key, text, kind, depth))?;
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
    /// block that the document has gets its text, kind, and depth, and each block that it
    /// does not have went. An app gives the ids of the blocks that its edits changed, made, or
    /// removed since the last save.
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
                (blocks[index].clone(), before)
            })
            .collect();
        self.save_blocks(id, changed, removed)
    }
}
