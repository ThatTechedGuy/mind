//! What: This file is responsible for the merge of two changes to one page: the text that the user
//! types, and a change from another program, such as an assistant.
//! Why: both start from the same saved text. The last save must not remove the change of the other
//! one, and the caret of the user must stay at its place in the text. The database, the Mac app, and the
//! iPhone app must get the same page.
//! How: `merge` compares each block with the saved one. A change of one side goes in. When both sides
//! changed the text of one block, both texts stay: apart when they are at different places, or else one
//! after the other. A block that one side removed stays when the other side changed it. The order comes
//! from the side that moved blocks, and the new blocks of the other side go after the block that was
//! before them. `whole` then gives each table its cells. `styles` merges the styles, and `turn` makes the
//! ops for a view.

mod common;
mod styles;
mod turn;

pub use common::common;
pub use turn::turn;

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use crate::{Block, BlockId, BlockKind, Document, Spans};

/// The page with the changes from `base` to `mine` and the changes from `base` to `theirs`. When both
/// changed the same value, such as the kind of a block, `mine` stays.
pub fn merge(base: &Document, mine: &Document, theirs: &Document) -> Document {
    // Undo merges with an old text, which can be less than a page now.
    if mine == base || mine == theirs {
        return whole(theirs.blocks().to_vec());
    }
    if theirs == base {
        return whole(mine.blocks().to_vec());
    }
    let [base_of, mine_of, theirs_of] = [base, mine, theirs].map(by_id);
    let my_changes = changed(mine, &base_of, &theirs_of);
    let their_changes = changed(theirs, &base_of, &mine_of);
    // A block of both, or a block of one side that is new or that changed there.
    let stays = |id: BlockId| match (mine_of.contains_key(&id), theirs_of.contains_key(&id)) {
        (true, true) => true,
        (true, false) => my_changes.contains(&id),
        (false, _) => their_changes.contains(&id),
    };
    let in_all = |document: &Document| -> Vec<BlockId> {
        let ids = document.blocks().iter().map(Block::id);
        ids.filter(|id| {
            base_of.contains_key(id) && mine_of.contains_key(id) && theirs_of.contains_key(id)
        })
        .collect()
    };
    let i_moved = in_all(mine) != in_all(base);
    let (first, second) = match i_moved {
        true => (mine, theirs),
        false => (theirs, mine),
    };

    // Each block with the block after it. `None` is the top of the page.
    let mut next: HashMap<Option<BlockId>, &Block> = HashMap::new();
    let mut last = None;
    for block in first.blocks().iter().filter(|block| stays(block.id())) {
        next.insert(last, block);
        last = Some(block.id());
    }
    let in_first = if i_moved { &mine_of } else { &theirs_of };
    let mut before = None;
    for block in second.blocks().iter().filter(|block| stays(block.id())) {
        if !in_first.contains_key(&block.id()) {
            // The blocks deeper than the new one are the children of a block before it, such as a
            // new row of the table above.
            let mut at = before;
            while let Some(child) = next.get(&at).filter(|next| next.depth() > block.depth()) {
                at = Some(child.id());
            }
            if let Some(after) = next.insert(at, block) {
                next.insert(Some(block.id()), after);
            }
        }
        before = Some(block.id());
    }

    let mut blocks = Vec::with_capacity(next.len());
    let mut at = None;
    while let Some(block) = next.get(&at) {
        at = Some(block.id());
        blocks.push(
            match (mine_of.get(&block.id()), theirs_of.get(&block.id())) {
                (Some(mine), Some(theirs)) => {
                    merge_block(base_of.get(&block.id()).copied(), mine, theirs)
                }
                _ => (*block).clone(),
            },
        );
    }
    whole(blocks)
}

/// The page with `blocks`, which the editor can show: the tables and the tabs have all their parts.
fn whole(mut blocks: Vec<Block>) -> Document {
    fill_rows(&mut blocks);
    remove_empty_tabs(&mut blocks);
    if blocks.is_empty() {
        // Each side removed the blocks that the other side kept. A page always has a block.
        blocks.push(Block::new(BlockId::new(), String::new()));
    }
    Document::new(blocks)
}

/// The blocks of `document` by their ids.
fn by_id(document: &Document) -> HashMap<BlockId, &Block> {
    let blocks = document.blocks().iter();
    blocks.map(|block| (block.id(), block)).collect()
}

/// The blocks of `document` that are new or not as in `base` and that `other` does not have. Also the
/// blocks above each of them, because a block needs its parent: a cell needs its row.
fn changed(
    document: &Document,
    base: &HashMap<BlockId, &Block>,
    other: &HashMap<BlockId, &Block>,
) -> HashSet<BlockId> {
    let mut changed = HashSet::new();
    let mut above: Vec<&Block> = Vec::new();
    for block in document.blocks() {
        while above
            .last()
            .is_some_and(|last| last.depth() >= block.depth())
        {
            above.pop();
        }
        above.push(block);
        let id = block.id();
        if !other.contains_key(&id) && base.get(&id).is_none_or(|old| *old != block) {
            changed.extend(above.iter().map(|block| block.id()));
        }
    }
    changed
}

/// The block with the changes of both sides. With no `base`, both sides made a block with the same id,
/// and `mine` stays.
fn merge_block(base: Option<&Block>, mine: &Block, theirs: &Block) -> Block {
    let Some(base) = base else {
        return mine.clone();
    };
    let kind = match mine.kind() == base.kind() {
        true => theirs.kind(),
        false => mine.kind(),
    };
    let depth = match mine.depth() == base.depth() {
        true => theirs.depth(),
        false => mine.depth(),
    };
    let same = |a: &Block, b: &Block| a.text() == b.text() && a.spans() == b.spans();
    let text = if same(mine, base) || same(mine, theirs) {
        theirs.clone()
    } else if same(theirs, base) {
        mine.clone()
    } else {
        let [mine, theirs] = styles::share(base, mine, theirs);
        match (mine.text() == base.text(), theirs.text() == base.text()) {
            (true, _) => theirs,
            (_, true) => mine,
            _ => merge_text(base.text(), &mine, &theirs),
        }
    };
    text.with_kind(kind, depth)
}

/// The block `mine` with the text of both. Both texts are not `base`.
// shortcut: each side is one change from its first to its last new character. When these two parts
// overlap, the user sees both texts. Compare the words if users and assistants often change different
// words of one block in the same second.
fn merge_text(base: &str, mine: &Block, theirs: &Block) -> Block {
    let (my_old, my_new) = difference(base, mine.text());
    let (their_old, their_new) = difference(base, theirs.text());
    let mut pieces = Pieces::default();
    // The places that do not touch, thus no typed letter goes into a new word of the other side.
    if my_old.end < their_old.start {
        // The text up to the change of the assistant is mine, and the rest is theirs.
        let end = my_new.end + (their_old.start - my_old.end);
        pieces.add(mine, 0..end);
        pieces.add(theirs, their_new.start..theirs.text().len());
    } else if their_old.end < my_old.start {
        let end = their_new.end + (my_old.start - their_old.end);
        pieces.add(theirs, 0..end);
        pieces.add(mine, my_new.start..mine.text().len());
    } else {
        // The whole words of both parts, or else two halves of words make a new one.
        let start = my_old.start.min(their_old.start);
        let start = base[..start].rfind(char::is_whitespace).map_or(0, |at| {
            at + base[at..].chars().next().map_or(0, char::len_utf8)
        });
        let end = my_old.end.max(their_old.end);
        let end = base[end..]
            .find(char::is_whitespace)
            .map_or(base.len(), |at| end + at);
        let rest = base.len() - end;
        let my_part = start..mine.text().len() - rest;
        let their_part = start..theirs.text().len() - rest;
        let (my_text, their_text) = (
            &mine.text()[my_part.clone()],
            &theirs.text()[their_part.clone()],
        );
        // One side has the text of the other, such as after two saves of one typed word.
        if my_text.contains(their_text) {
            return mine.clone();
        }
        if their_text.contains(my_text) {
            return theirs.clone();
        }
        pieces.add(mine, 0..my_part.end);
        pieces.text.push(' ');
        pieces.add(theirs, their_part.start..theirs.text().len());
    }
    Block::new(mine.id(), pieces.text).with_spans(pieces.spans)
}

/// A text with its styles, from parts of other texts.
#[derive(Default)]
struct Pieces {
    text: String,
    spans: Spans,
}

impl Pieces {
    /// Adds the bytes `range` of the text of `block`.
    fn add(&mut self, block: &Block, range: Range<usize>) {
        let new = block.spans().slice(range.clone());
        self.spans.append(self.text.len(), &new, range.len());
        self.text.push_str(&block.text()[range]);
    }
}

/// The bytes of `old` that are not in `new`, and the bytes of `new` in their place. The text before and
/// after them is the same.
fn difference(old: &str, new: &str) -> (Range<usize>, Range<usize>) {
    let same = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
    let start: usize = same.map(|(a, _)| a.len_utf8()).sum();
    let ends = old[start..].chars().rev().zip(new[start..].chars().rev());
    let end: usize = ends
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (start..old.len() - end, start..new.len() - end)
}

/// Gives each row of a table the same number of cells. One side can add a column while the other side
/// adds a row. A table that lost all its rows goes, such as when each side removed one of two rows.
fn fill_rows(blocks: &mut Vec<Block>) {
    let is_table = |block: &Block| block.kind().table().is_some();
    // From the end, thus the places of the tables before stay correct.
    let mut before = blocks.len();
    while let Some(table) = blocks[..before].iter().rposition(is_table) {
        before = table;
        let depth = blocks[table].depth();
        let parts = blocks[table + 1..].iter();
        let len = parts.take_while(|block| block.depth() > depth).count();
        let mut rows: Vec<Vec<Block>> = Vec::new();
        for block in &blocks[table + 1..=table + len] {
            match rows.last_mut() {
                Some(row) if block.kind() != BlockKind::TableRow => row.push(block.clone()),
                _ => rows.push(vec![block.clone()]),
            }
        }
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        if width < 2 {
            blocks.drain(table..=table + len);
            continue;
        }
        for row in &mut rows {
            let depth = row[0].depth() + 1;
            row.resize_with(width, || {
                Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, depth)
            });
        }
        blocks.splice(table + 1..=table + len, rows.into_iter().flatten());
    }
}

/// Removes each tabs block with no tab in it, such as when each side removed the other one of two tabs.
fn remove_empty_tabs(blocks: &mut Vec<Block>) {
    for index in (0..blocks.len()).rev() {
        let depth = blocks[index].depth();
        let has_tab = blocks
            .get(index + 1)
            .is_some_and(|next| next.depth() > depth);
        if matches!(blocks[index].kind(), BlockKind::Tabs { .. }) && !has_tab {
            blocks.remove(index);
        }
    }
}

#[cfg(test)]
mod tests;
