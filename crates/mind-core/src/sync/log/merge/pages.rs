//! What: This file is responsible for the merge of the text of a page that both devices changed. It makes
//! the agreed text, the text of this device, and the text of the other device, and merges them.
//! Why: the rows of the blocks are not enough. A row and a column of one table, or a tab and a line in it,
//! are different rows, and together they can break the table or the tabs. The merge of slice 10 keeps the
//! structure, and keeps both texts when both devices changed the same words.
//! How: the agreed text is the blocks of the page with the agreed version of each block that this device
//! changed. The text of the other device is the agreed text with the rows that came. `mind_editor::merge`
//! gives the page. Before the merge, both whole versions go into the history of the page. A merge whose
//! result is one of the two versions loses no text, and keeps no version.

use std::collections::HashMap;

use mind_editor::{Block, Document, merge, texts_meet, try_merge};
use rusqlite::{Connection, types::Value};
use uuid::Uuid;

use super::whole::table;
use crate::{
    PageId, Result,
    history::keep_both,
    pages::storage::blocks,
    sync::{
        SyncError,
        conflicts::{Met, Note},
        marks::key as key_sql,
        rows::{Change, Row, column, hex},
    },
};

/// The merge of the text of one page.
pub(super) struct PageMerge {
    page: PageId,
    /// The title and the text of each side.
    mine: (String, Document),
    theirs: (String, Document),
    merged: Document,
    /// The keys of the blocks whose texts both sides changed at the same words.
    met: Vec<String>,
    /// Whether a table that both changed is two tables now.
    doubled: bool,
}

/// The rows of one page that both devices changed.
pub(super) struct Sides<'a> {
    /// The key of the page.
    pub(super) page: &'a str,
    /// The changes of this device to the blocks that are in the page now, or that were in it.
    pub(super) mine: &'a [&'a Change],
    /// The rows of the other device of the blocks that are in the page, or that were in it.
    pub(super) theirs: &'a [&'a Row],
    /// The title of the page on each device.
    pub(super) titles: [String; 2],
}

/// Merges the text of the page of `sides`, before the rows of the other device are written.
pub(super) fn prepare(db: &Connection, sides: Sides<'_>) -> Result<PageMerge> {
    let page = PageId(id(sides.page)?);
    let blocks_table = table("block");
    let sql = format!(
        "SELECT {}, {} FROM block WHERE page_id = ?1",
        key_sql(blocks_table, None),
        blocks_table.values().join(", ")
    );
    let changed: HashMap<&str, &Change> = sides
        .mine
        .iter()
        .map(|change| (change.row.key.as_str(), *change))
        .collect();
    let mut base: HashMap<String, Vec<Value>> = HashMap::new();
    let mut rows = db.prepare_cached(&sql)?;
    let mut found = rows.query([page.0])?;
    while let Some(row) = found.next()? {
        let key: String = row.get(0)?;
        if changed.contains_key(key.as_str()) {
            continue;
        }
        let values = (1..=blocks_table.values().len()).map(|at| row.get(at));
        base.insert(key, values.collect::<rusqlite::Result<_>>()?);
    }
    for change in sides.mine {
        if let Some(agreed) = change.agreed.as_ref().filter(|own| is_in(own, sides.page)) {
            base.insert(change.row.key.clone(), agreed.clone());
        }
    }
    let mut theirs = base.clone();
    for row in sides.theirs {
        match row.values.as_ref().filter(|own| is_in(own, sides.page)) {
            Some(values) => theirs.insert(row.key.clone(), values.clone()),
            None => theirs.remove(&row.key),
        };
    }
    let mine = Document::new(blocks::load(db, page)?);
    // A block whose texts meet gets a mark: both of its texts stay, one after the other.
    let text_at = column(blocks_table, "text");
    let text = |rows: &HashMap<String, Vec<Value>>, key: &str| match rows.get(key) {
        Some(values) => match &values[text_at] {
            Value::Text(text) => Some(text.clone()),
            _ => None,
        },
        None => None,
    };
    let my_texts: HashMap<String, &str> = mine
        .blocks()
        .iter()
        .map(|block| (hex(block.id().uuid().as_bytes()), block.text()))
        .collect();
    let met: Vec<String> = sides
        .theirs
        .iter()
        .filter(|row| changed.contains_key(row.key.as_str()))
        .filter(|row| {
            let texts = (text(&base, &row.key), my_texts.get(&row.key));
            let (Some(old), Some(own)) = texts else {
                return false;
            };
            text(&theirs, &row.key).is_some_and(|other| texts_meet(&old, own, &other))
        })
        .map(|row| row.key.clone())
        .collect();
    let (base, theirs) = (document(&base)?, document(&theirs)?);
    let (merged, doubled) = match try_merge(&base, &mine, &theirs) {
        Some(merged) => (merged, false),
        None => (merge(&base, &mine, &theirs), true),
    };
    let [my_title, their_title] = sides.titles;
    Ok(PageMerge {
        page,
        met,
        mine: (my_title, mine),
        theirs: (their_title, theirs),
        merged,
        doubled,
    })
}

/// Gives the page of `merge` its merged text at `now`, after the rows of the other device are written. When
/// the text is new, both versions go into the history of the page first. Returns a note for each block that
/// both changed at the same words, or for the page when a table that both changed is two tables now.
pub(super) fn finish(db: &Connection, merge: &PageMerge, now: i64) -> Result<Vec<Note>> {
    let (mine, theirs) = (&merge.mine.1, &merge.theirs.1);
    let mut notes = Vec::new();
    if merge.merged != *mine && merge.merged != *theirs {
        let mine = (merge.mine.0.as_str(), mine);
        let theirs = (merge.theirs.0.as_str(), theirs);
        let version = keep_both(db, merge.page, mine, theirs, now)?;
        let mut keys: Vec<(&'static str, String)> =
            merge.met.iter().map(|key| ("block", key.clone())).collect();
        if merge.doubled && keys.is_empty() {
            keys.push(("page", merge.page.0.simple().to_string().to_uppercase()));
        }
        notes.extend(keys.into_iter().map(|(table, key)| Note {
            met: Met::Merged,
            page: Some(merge.page.0),
            table,
            key,
            column: None,
            other: None,
            version: Some(version.0),
        }));
    }
    blocks::replace(db, merge.page, &merge.merged, now)?;
    Ok(notes)
}

/// The key of the page that the block with `values` is in.
pub(super) fn page_of(values: &[Value]) -> Option<String> {
    match &values[column(table("block"), "page_id")] {
        Value::Blob(id) => Some(hex(id)),
        _ => None,
    }
}

/// Whether the block with `values` is in the page `page`.
fn is_in(values: &[Value], page: &str) -> bool {
    page_of(values).as_deref() == Some(page)
}

/// The page of the blocks in `rows`, by key, in the order of their order keys. Two devices can give one key
/// to two blocks: the id sorts them.
fn document(rows: &HashMap<String, Vec<Value>>) -> Result<Document> {
    let blocks = table("block");
    let at = |name| column(blocks, name);
    let mut sorted: Vec<(&String, &Vec<Value>)> = rows.iter().collect();
    let order = |values: &Vec<Value>| match &values[at("order_key")] {
        Value::Text(key) => key.clone(),
        _ => String::new(),
    };
    sorted.sort_by_cached_key(|(key, values)| (order(values), (*key).clone()));
    let page = sorted.into_iter().map(|(key, values)| -> Result<Block> {
        let text = match &values[at("text")] {
            Value::Text(text) => text.clone(),
            _ => return Err(SyncError::Damaged.into()),
        };
        let number = |name| match values[at(name)] {
            Value::Integer(number) => u8::try_from(number).ok(),
            _ => None,
        };
        let bytes = |name| match &values[at(name)] {
            Value::Blob(bytes) => Some(bytes.as_slice()),
            _ => None,
        };
        let asset = match &values[at("asset")] {
            Value::Blob(bytes) => Some(Uuid::from_slice(bytes).map_err(|_| SyncError::Damaged)?),
            _ => None,
        };
        let block = (|| {
            let (code, depth) = (number("kind")?, number("depth")?);
            blocks::block(
                id(key).ok()?,
                text,
                code,
                depth,
                bytes("styles")?,
                bytes("data")?,
                asset,
            )
        })();
        Ok(block.ok_or(SyncError::Damaged)?)
    });
    Ok(Document::new(page.collect::<Result<_>>()?))
}

/// The id of the row with the key `key`, which has 32 hexadecimal digits.
fn id(key: &str) -> Result<Uuid> {
    Ok(Uuid::try_parse(key).map_err(|_| SyncError::Damaged)?)
}
