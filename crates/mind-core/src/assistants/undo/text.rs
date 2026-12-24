//! What: This file is responsible for Undo of a change to the text of a page.
//! Why: the user can have written in the page since. A merge of the old text with the text of now is a new case for each
//! kind of block, and a wrong one damages the page. Thus Undo works only when the answer is certain.
//! How: each block that the change touched must still be as the assistant left it. When the change added, removed, or
//! moved a block, or gave one another kind or depth, the page must also have the same blocks, kinds, and depths as
//! after the change. Then the old values go back into the touched blocks, and the later text of the user in the other
//! blocks stays. Else Undo takes nothing back, and the user goes back in the page history.

use std::collections::{HashMap, HashSet};

use mind_editor::{Block, BlockId, Document};
use rusqlite::Connection;

use super::super::ChangeId;
use crate::{Error, PageId, Result, history, pages::storage::blocks};

/// Takes back the changed blocks of page `page`, or gives `Error::PageChanged`.
pub(super) fn undo_text(
    db: &Connection,
    id: ChangeId,
    page: PageId,
    author: Option<&str>,
    now: i64,
) -> Result<()> {
    if !history::before_change(db, page, author, now)? {
        return Ok(());
    }
    let text = blocks::load(db, page)?;
    // The order key is not here, because the keys of a page can change while its order stays. `list` has the order.
    // A block that is not there has only NULL, as a removed block has after the change.
    let columns = blocks::COLUMNS.split(", ");
    let value = columns.map(|column| format!("WHEN '{column}' THEN block.{column}"));
    let value = value.collect::<Vec<_>>().join(" ");
    // The first build with assistants kept fewer values of a changed block, and no list for a new kind. Then nothing
    // proves what the user changed since.
    let (is_left, has_all, has_new_place): (bool, bool, bool) = db
        .prepare_cached(&format!(
            "SELECT NOT EXISTS (SELECT 1 FROM assistant_cell AS cell \
             LEFT JOIN block ON block.id = unhex(cell.row) AND block.page_id = cell.page_id \
             WHERE change_id = ?1 AND cell.kind = 'block' AND cell.page_id = ?2 \
             AND name NOT IN ('order_key', 'page_id') AND after IS NOT CASE name {value} END), \
             NOT EXISTS (SELECT 1 FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 AND name <> 'order_key' \
             GROUP BY row HAVING sum(name IN ('text', 'depth')) < 2), \
             EXISTS (SELECT 1 FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 \
             AND name IN ('kind', 'depth', 'order_key') AND before IS NOT after)"
        ))?
        .query_row((id.0, page.0), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
    // The blocks after the change, when it changed more than texts, with their order keys then.
    let list: Vec<(BlockId, u8, u8, String)> = db
        .prepare_cached(
            "SELECT unhex(value ->> 0), value ->> 2, value ->> 3, value ->> 1 \
             FROM assistant_cell, json_each(before) \
             WHERE change_id = ?1 AND kind = 'page_blocks' AND page_id = ?2 ORDER BY value ->> 1",
        )?
        .query_map((id.0, page.0), |row| {
            let id = BlockId::from_uuid(row.get(0)?);
            Ok((id, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let places = list.iter().map(|&(id, kind, depth, _)| (id, kind, depth));
    let places_now = text
        .iter()
        .map(|block| (block.id(), block.kind().code(), block.depth()));
    if !is_left || !has_all || has_new_place && !places.eq(places_now) {
        return Err(Error::PageChanged);
    }

    // The touched blocks before the change, with their order keys. A key that did not change is NULL.
    let columns = blocks::COLUMNS.split(", ").map(|column| {
        format!("iif(max(name = '{column}'), max(iif(name = '{column}', before, NULL)), block.{column}) AS {column}")
    });
    let columns = columns.collect::<Vec<_>>().join(", ");
    let old: Vec<(Block, Option<String>)> = db
        .prepare_cached(&format!(
            "SELECT * FROM (SELECT {columns}, max(iif(name = 'order_key', before, NULL)) AS old_key \
             FROM assistant_cell AS cell LEFT JOIN block ON block.id = unhex(cell.row) \
             WHERE change_id = ?1 AND cell.kind = 'block' AND cell.page_id = ?2 \
             GROUP BY cell.row) WHERE id IS NOT NULL"
        ))?
        .query_map((id.0, page.0), |row| {
            Ok((blocks::read(row)?, row.get("old_key")?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut old: HashMap<BlockId, (Block, Option<String>)> =
        old.into_iter().map(|old| (old.0.id(), old)).collect();
    let before = if list.is_empty() {
        let blocks = text.into_iter();
        blocks
            .map(|block| old.remove(&block.id()).map_or(block, |(old, _)| old))
            .collect()
    } else {
        let made: HashSet<BlockId> = db
            .prepare_cached(
                "SELECT unhex(row) FROM assistant_cell WHERE change_id = ?1 AND kind = 'block' \
                 AND page_id = ?2 AND name = 'id' AND before IS NULL",
            )?
            .query_map((id.0, page.0), |row| row.get(0).map(BlockId::from_uuid))?
            .collect::<rusqlite::Result<_>>()?;
        let stays = text.into_iter().zip(list);
        let stays = stays.filter(|(block, _)| !made.contains(&block.id()));
        let mut blocks: Vec<(String, Block)> = stays
            .map(|(block, (id, _, _, key))| match old.remove(&id) {
                Some((old, old_key)) => (old_key.unwrap_or(key), old),
                None => (key, block),
            })
            .collect();
        // The blocks that the change removed.
        let gone = old.into_values();
        blocks.extend(gone.filter_map(|(block, key)| Some((key?, block))));
        blocks.sort_by(|(a, _), (b, _)| a.cmp(b));
        blocks.into_iter().map(|(_, block)| block).collect()
    };
    blocks::replace(db, page, &Document::new(before), now)?;
    Ok(())
}
