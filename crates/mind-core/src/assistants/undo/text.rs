//! What: This file is responsible for Undo of a change to the text of a page.
//! Why: the user can have written in the page since. Only the part of the assistant must go back.
//! How: it builds the page before the change and the page after it, from the values that the change kept. The
//! page of now is a change of the second one, and Undo is another change of it, thus `merge` joins them. The
//! blocks that the user made since are in none of the two, and `merge` finds their places. A change in a page with
//! a table also kept the places of all the blocks, because only they tell the row and the column of a cell.

use std::collections::{HashMap, HashSet};

use mind_editor::{Block, BlockId, BlockKind, Document, Table, merge};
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
    let mut text = Vec::new();
    let mut present: HashMap<BlockId, (Block, String)> = HashMap::new();
    let mut rows = query.query([page.0])?;
    while let Some(row) = rows.next()? {
        let block = blocks::read(row)?;
        text.push(block.clone());
        present.insert(block.id(), (block, row.get("order_key")?));
    }
    let touched: HashSet<BlockId> = db
        .prepare_cached(
            "SELECT DISTINCT unhex(row) FROM assistant_cell \
             WHERE change_id = ?1 AND kind = 'block' AND page_id = ?2 \
             AND (name = 'id' OR unhex(row) IN (SELECT id FROM block))",
        )?
        .query_map((id.0, page.0), |row| row.get(0).map(BlockId::from_uuid))?
        .collect::<rusqlite::Result<_>>()?;
    // All the blocks after the change, with their places then. A block that is not in this list is of the user, and
    // the merge finds its place. A page with no table has no list: a new block of the user is then on both sides.
    let mut others: HashMap<BlockId, (Block, String)> = HashMap::new();
    let mut places = db.prepare_cached(
        "SELECT unhex(value ->> 0), value ->> 1, value ->> 2, value ->> 3 \
         FROM assistant_cell, json_each(before) \
         WHERE change_id = ?1 AND assistant_cell.kind = 'page_blocks' AND page_id = ?2",
    )?;
    let mut places = places.query((id.0, page.0))?;
    while let Some(place) = places.next()? {
        let (id, code): (_, u8) = (BlockId::from_uuid(place.get(0)?), place.get(2)?);
        let block = match present.get(&id) {
            Some((block, _)) => block.clone(),
            None => {
                let mut parts = [
                    BlockKind::Table(Table::NEW),
                    BlockKind::TableRow,
                    BlockKind::CELL,
                ]
                .into_iter();
                let kind = parts.find(|kind| kind.code() == code);
                Block::new(id, String::new())
                    .with_kind(kind.unwrap_or(BlockKind::Paragraph), place.get(3)?)
            }
        };
        others.insert(id, (block, place.get(1)?));
    }
    if others.is_empty() {
        others.clone_from(&present);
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
    // shortcut: when a page with no table got new order keys since, the blocks that come back can be at another
    // place. Keep the list for each page if a user sees it.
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
        // The user removed this table or this row since. A part of it does not come back alone.
        let is_gone = |id: BlockId| !present.contains_key(&id) && !touched.contains(&id);
        let (mut no_table, mut no_row) = (false, false);
        blocks.retain(|(_, block)| {
            if block.kind().table().is_some() {
                no_table = is_gone(block.id());
                !no_table
            } else if block.kind() == BlockKind::TableRow {
                no_row = no_table || is_gone(block.id());
                !no_row
            } else {
                !(block.kind().is_cell() && no_row)
            }
        });
        Ok(Document::new(
            blocks.into_iter().map(|(_, block)| block).collect(),
        ))
    };
    let (before, after) = (side("before")?, side("after")?);
    blocks::replace(db, page, &merge(&after, &Document::new(text), &before), now)?;
    Ok(())
}
