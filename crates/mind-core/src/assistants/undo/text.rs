//! What: This file is responsible for Undo of a change to the text of a page.
//! Why: the user can have written in the page since. Only the part of the assistant must go back.
//! How: it builds the page before the change and the page after it, from the values that the change kept. The
//! page of now is a change of the second one, and Undo is another change of it, thus `merge` joins them. The
//! blocks that the user made since are in none of the two, and `merge` finds their places. A change that
//! added, removed, or moved a block also kept the places of all the blocks, because only they tell the place of a
//! block that comes back. When the user also changed the rows or the columns of a table that the assistant changed,
//! Undo takes nothing back: the user goes back in the page history.

use std::collections::{HashMap, HashSet};

use mind_editor::{Block, BlockId, BlockKind, Document, try_merge};
use rusqlite::Connection;

use super::super::ChangeId;
use crate::{Error, PageId, Result, history, pages::storage::blocks};

/// Takes back the changed blocks of page `page`. The new text of the user stays.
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
    let text = Document::new(blocks::load(db, page)?);
    let present: HashMap<BlockId, &Block> = text
        .blocks()
        .iter()
        .map(|block| (block.id(), block))
        .collect();
    let touched: HashSet<BlockId> = db
        .prepare_cached(
            "SELECT DISTINCT unhex(row) FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 \
             AND (name = 'id' OR unhex(row) IN (SELECT id FROM block))",
        )?
        .query_map((id.0, page.0), |row| row.get(0).map(BlockId::from_uuid))?
        .collect::<rusqlite::Result<_>>()?;
    // All the blocks after the change, with their places then. A block that is not in this list is of the user, and
    // the merge finds its place. A change of the texts alone has no list: a new block of the user is then on both
    // sides.
    let others: HashMap<BlockId, (Block, String)> = db
        .prepare_cached(
            "WITH list (places) AS (SELECT before FROM assistant_cell \
                 WHERE change_id = ?1 AND kind = 'page_blocks' AND page_id = ?2) \
             SELECT unhex(value ->> 0), value ->> 1, value ->> 2, value ->> 3 FROM list, json_each(places) \
             UNION ALL SELECT id, order_key, kind, depth FROM block \
                 WHERE page_id = ?2 AND NOT EXISTS (SELECT 1 FROM list)",
        )?
        .query_map((id.0, page.0), |row| {
            let id = BlockId::from_uuid(row.get(0)?);
            let kind = BlockKind::from_code(row.get(2)?).unwrap_or(BlockKind::Paragraph);
            // The text of a block that the user removed since is not known. It can come back as the parent of a block.
            let gone = Block::new(id, String::new()).with_kind(kind, row.get(3)?);
            let block = present.get(&id).map_or(gone, |block| (*block).clone());
            Ok((id, (block, row.get(1)?)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    // The order keys that the change gave.
    let moved: HashMap<BlockId, [Option<String>; 2]> = db
        .prepare_cached(
            "SELECT unhex(row), before, after FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 AND name = 'order_key'",
        )?
        .query_map((id.0, page.0), |row| {
            Ok((BlockId::from_uuid(row.get(0)?), [row.get(1)?, row.get(2)?]))
        })?
        .collect::<rusqlite::Result<_>>()?;
    // The page before or after the change. A block that the assistant did not touch is as it is now.
    let side = |side: &str| -> rusqlite::Result<Document> {
        let key = |block: BlockId| match moved.get(&block) {
            Some([before, after]) => if side == "before" { before } else { after }.clone(),
            None => others.get(&block).map(|(_, key)| key.clone()),
        };
        let same = others.keys().filter(|block| !touched.contains(block));
        let mut blocks: Vec<(Option<String>, Block)> = same
            .map(|block| (key(*block), others[block].0.clone()))
            .collect();
        let columns = blocks::COLUMNS.split(", ");
        let columns = columns.map(|column| {
            format!("iif(max(name = '{column}'), max(iif(name = '{column}', cell.{side}, NULL)), block.{column}) AS {column}")
        });
        let columns = columns.collect::<Vec<_>>().join(", ");
        // A block that the user removed since has no `id`, thus it does not come back.
        let mut query = db.prepare_cached(&format!(
            "SELECT * FROM (SELECT {columns} \
             FROM assistant_cell AS cell \
             LEFT JOIN block ON block.id = unhex(cell.row) \
             WHERE change_id = ?1 AND cell.kind = 'block' AND cell.page_id = ?2 \
             GROUP BY cell.row) WHERE id IS NOT NULL"
        ))?;
        for block in query.query_map((id.0, page.0), blocks::read)? {
            let block = block?;
            blocks.push((key(block.id()), block));
        }
        blocks.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(Document::new(
            blocks.into_iter().map(|(_, block)| block).collect(),
        ))
    };
    let (before, after) = (side("before")?, side("after")?);
    // The user brought a removed block back since, such as with ⌘Z. It is the block of now, and its old text does not
    // come a second time.
    let left: HashSet<BlockId> = after.blocks().iter().map(Block::id).collect();
    let before = before
        .blocks()
        .iter()
        .map(|block| match present.get(&block.id()) {
            Some(now) if !left.contains(&block.id()) => (*now).clone(),
            _ => block.clone(),
        });
    let before = Document::new(before.collect());
    let page_now = try_merge(&after, &text, &before).ok_or(Error::TableChanged)?;
    blocks::replace(db, page, &page_now, now)?;
    Ok(())
}
