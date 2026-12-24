//! What: This file is responsible for Undo of a change to the text of a page.
//! Why: the user can have written in the page since. Only the part of the assistant must go back.
//! How: it builds the page before the change and the page after it, from the values that the change kept. The
//! page of now is a change of the second one, and Undo is another change of it, thus `merge` joins them. The
//! blocks that the user made since are in none of the two, and `merge` finds their places. A change of a table
//! also kept the places of all its rows and cells, because only they tell the column of a cell.

use std::collections::{HashMap, HashSet};

use mind_editor::{Block, BlockId, BlockKind, Document, merge};
use rusqlite::Connection;

use super::super::ChangeId;
use crate::{PageId, Result, history, pages::storage::blocks};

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
    let mut query = db.prepare_cached(&format!(
        "SELECT {}, order_key FROM block WHERE page_id = ?1 ORDER BY order_key",
        blocks::COLUMNS
    ))?;
    let rows: Vec<(Block, String)> = query
        .query_map([page.0], |row| {
            Ok((blocks::read(row)?, row.get("order_key")?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let touched: HashSet<BlockId> = db
        .prepare_cached(
            "SELECT DISTINCT unhex(row) FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 \
             AND (name = 'id' OR unhex(row) IN (SELECT id FROM block))",
        )?
        .query_map((id.0, page.0), |row| row.get(0).map(BlockId::from_uuid))?
        .collect::<rusqlite::Result<_>>()?;
    // The other blocks at the time of the change. A newer block is of the user, and the merge finds its place. A
    // row or a cell of a table has its old place, also when the user moved or removed it since.
    let mut others: HashMap<BlockId, (Block, String)> = rows
        .iter()
        .filter(|(block, _)| block.id().uuid() < id.0)
        .map(|(block, key)| (block.id(), (block.clone(), key.clone())))
        .collect();
    let mut parts = db.prepare_cached(
        "SELECT unhex(value ->> 0), value ->> 1, value ->> 2, value ->> 3 \
         FROM assistant_cell, json_each(before) \
         WHERE change_id = ?1 AND assistant_cell.kind = 'table' AND page_id = ?2",
    )?;
    let mut parts = parts.query((id.0, page.0))?;
    while let Some(part) = parts.next()? {
        let block = BlockId::from_uuid(part.get(0)?);
        let kind = if part.get(2)? {
            BlockKind::TableRow
        } else {
            BlockKind::CELL
        };
        let gone = Block::new(block, String::new()).with_kind(kind, part.get(3)?);
        others.entry(block).or_insert((gone, String::new())).1 = part.get(1)?;
    }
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
    // shortcut: when the page got new order keys since, the blocks that come back can be at another
    // place. Keep the order in the change if a user sees it.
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
    let text = Document::new(rows.into_iter().map(|(block, _)| block).collect());
    blocks::replace(db, page, &merge(&after, &text, &before), now)?;
    Ok(())
}
