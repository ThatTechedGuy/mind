//! What: This file is responsible for the merge of two changes to one page: the text that the user
//! types, and a change from another program, such as an assistant.
//! Why: both start from the same saved text. The last save must not remove the change of the other
//! one, and the caret of the user must stay at its place in the text. The database, the Mac app, and the
//! iPhone app must get the same page.
//! How: `merge` compares each block with the saved one. A change of one side goes in. When both sides
//! changed the text of one block, both texts stay: apart when they are at different places, or else one
//! after the other. A block that one side removed stays when the other side changed it. The order comes
//! from the side that moved blocks, and the new blocks of the other side go after the block that was
//! before them. A table is one unit: its cells merge only when both sides have the same rows and columns, and else
//! both tables stay. `repair` keeps the structure, `styles` merges the styles, and `turn` makes the ops for a view.

mod common;
mod repair;
mod styles;
mod turn;

pub use common::common;
pub use turn::turn;

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use crate::{Block, BlockId, BlockKind, Document, Spans};
use repair::{OwnTabs, is_part, repair};

/// A block, or a table with all its rows and cells.
type Unit<'a> = &'a [Block];

/// The page with the changes from `base` to `mine` and the changes from `base` to `theirs`. When both
/// changed the same value, such as the kind of a block, `mine` stays. When both changed a table and its rows or
/// columns are not the same, the page has both tables.
pub fn merge(base: &Document, mine: &Document, theirs: &Document) -> Document {
    merge_units(base, mine, theirs).0
}

/// As `merge`, or `None` when both sides changed a table and its rows or columns are not the same.
pub fn try_merge(base: &Document, mine: &Document, theirs: &Document) -> Option<Document> {
    let (page, is_clear) = merge_units(base, mine, theirs);
    is_clear.then_some(page)
}

/// The merged page, and whether each table that both sides changed has the same rows and columns.
fn merge_units(base: &Document, mine: &Document, theirs: &Document) -> (Document, bool) {
    if mine == base || mine == theirs {
        return (whole(theirs.blocks().to_vec(), None), true);
    }
    if theirs == base {
        return (whole(mine.blocks().to_vec(), None), true);
    }
    let [base_of, mine_of, theirs_of] = [base, mine, theirs].map(by_id);
    let my_changes = changed(mine, &base_of, &theirs_of);
    let their_changes = changed(theirs, &base_of, &mine_of);
    // A unit of both, or a unit of one side that is new or that changed there.
    let stays = |id: BlockId| match (mine_of.contains_key(&id), theirs_of.contains_key(&id)) {
        (true, true) => true,
        (true, false) => my_changes.contains(&id),
        (false, _) => their_changes.contains(&id),
    };
    let in_all = |document: &Document| -> Vec<BlockId> {
        let ids = units(document).map(|unit| unit[0].id());
        ids.filter(|id| {
            base_of.contains_key(id) && mine_of.contains_key(id) && theirs_of.contains_key(id)
        })
        .collect()
    };
    let places = |document: &Document| -> Vec<_> {
        let blocks = document.blocks().iter();
        blocks.map(|block| (block.id(), block.depth())).collect()
    };
    // The other side can also change only texts. A new parent does not always change the order.
    let i_moved = in_all(mine) != in_all(base) || places(theirs) == places(base);
    let (first, second) = match i_moved {
        true => (mine, theirs),
        false => (theirs, mine),
    };

    // Each unit with the unit after it. `None` is the top of the page.
    let mut next: HashMap<Option<BlockId>, Unit<'_>> = HashMap::new();
    let mut last = None;
    for unit in units(first).filter(|unit| stays(unit[0].id())) {
        next.insert(last, unit);
        last = Some(unit[0].id());
    }
    let in_first = if i_moved { &mine_of } else { &theirs_of };
    let mut before = None;
    for unit in units(second).filter(|unit| stays(unit[0].id())) {
        let id = unit[0].id();
        if !in_first.contains_key(&id) {
            // The blocks deeper than the new one are the children of a block before it.
            let is_child = |next: &&Unit<'_>| next[0].depth() > unit[0].depth();
            let mut at = before;
            while let Some(child) = next.get(&at).filter(is_child) {
                at = Some(child[0].id());
            }
            if let Some(after) = next.insert(at, unit) {
                next.insert(Some(id), after);
            }
        }
        before = Some(id);
    }

    let mut blocks = Vec::with_capacity(next.len());
    let (mut at, mut is_clear) = (None, true);
    while let Some(unit) = next.get(&at) {
        let id = unit[0].id();
        at = Some(id);
        let base = base_of.get(&id).copied();
        match (mine_of.get(&id), theirs_of.get(&id)) {
            (Some(mine), Some(theirs)) if has_same_parts(mine, theirs) => {
                let base = base.unwrap_or_default();
                let base: HashMap<_, _> = base.iter().map(|block| (block.id(), block)).collect();
                blocks.extend(mine.iter().zip(*theirs).map(|(mine, theirs)| {
                    merge_block(base.get(&mine.id()).copied(), mine, theirs)
                }));
            }
            (Some(mine), Some(theirs)) if base == Some(*mine) => blocks.extend_from_slice(theirs),
            (Some(mine), Some(theirs)) if base == Some(*theirs) => blocks.extend_from_slice(mine),
            // shortcut: nobody can tell which row or column of one side is which one of the other side, thus both
            // tables stay, and the user picks. Each such change of an assistant during the typing adds a table. Match the rows
            // and the columns only with ids that all sides keep.
            (Some(mine), Some(theirs)) => {
                is_clear = false;
                blocks.extend_from_slice(mine);
                blocks.extend(theirs.iter().map(copy));
            }
            // A side that changed a table keeps it when the other side removed it.
            _ => {
                is_clear &= base.is_none() || unit[0].kind().table().is_none();
                blocks.extend_from_slice(unit);
            }
        }
    }
    // Each side moved one row to another table. Both rows stay, and an id is there once.
    let mut ids = HashSet::with_capacity(blocks.len());
    for block in &mut blocks {
        if !ids.insert(block.id()) {
            is_clear = false;
            *block = copy(block);
        }
    }
    // Each tab goes to the tabs block of the side that moved it, or else to the one that it has in `first`. When both
    // sides changed the order, only `first` tells the tabs block and the depths of a tab. They must fit to the order.
    let both_moved = [mine, theirs]
        .iter()
        .all(|page| in_all(page) != in_all(base));
    let [old_tabs, first_tabs, mut second_tabs] = [base, first, second].map(tabs_of);
    if both_moved {
        let mut depths = HashMap::new();
        for (at, block) in first.blocks().iter().enumerate() {
            if first_tabs.get(&block.id()) != second_tabs.get(&block.id()) {
                let branch = first.blocks()[at..first.children_end(at)].iter();
                depths.extend(branch.map(|block| (block.id(), block.depth())));
            }
        }
        for block in &mut blocks {
            if let Some(&depth) = depths.get(&block.id()) {
                *block = block.clone().with_kind(block.kind(), depth);
            }
        }
    }
    second_tabs.retain(|tab, _| {
        let tabs = first_tabs.get(tab);
        tabs.is_none() || !both_moved && tabs == old_tabs.get(tab)
    });
    (whole(blocks, Some([&second_tabs, &first_tabs])), is_clear)
}

/// The tabs block of each tab of `document`.
fn tabs_of(document: &Document) -> HashMap<BlockId, BlockId> {
    let blocks = document.blocks();
    let tabs = (0..blocks.len()).filter(|&at| blocks[at].kind().active_tab().is_some());
    let tabs = tabs.flat_map(|at| {
        let inside = blocks[at..document.children_end(at)].iter();
        let own = inside.filter(move |own| own.depth() == blocks[at].depth() + 1);
        own.map(move |own| (own.id(), blocks[at].id()))
    });
    tabs.collect()
}

/// The blocks of `document`, with each table as one unit.
fn units(document: &Document) -> impl Iterator<Item = Unit<'_>> {
    let blocks = document.blocks();
    blocks.chunk_by(|_, next| is_part(next))
}

fn has_same_parts(a: Unit<'_>, b: Unit<'_>) -> bool {
    a.iter().map(Block::id).eq(b.iter().map(Block::id))
}

/// `block` with a new id.
fn copy(block: &Block) -> Block {
    Block::new(BlockId::new(), block.text().to_owned())
        .with_spans(block.spans().clone())
        .with_kind(block.kind(), block.depth())
}

/// The page with `blocks`, which the editor can show. `own_tabs` is for `repair`.
fn whole(blocks: Vec<Block>, own_tabs: Option<OwnTabs<'_>>) -> Document {
    // One side made a divider of a text, and the other side wrote in it. The text stays in its block, thus the caret
    // stays in it, and a new divider comes after it.
    let blocks = blocks.into_iter().flat_map(|block| {
        let (kind, depth) = (block.kind(), block.depth());
        if !kind.hides_text() || block.text().is_empty() {
            return [Some(block), None];
        }
        let empty = Block::new(BlockId::new(), String::new()).with_kind(kind, depth);
        [
            Some(block.with_kind(BlockKind::Paragraph, depth)),
            Some(empty),
        ]
    });
    let mut blocks = blocks.flatten().collect();
    repair(&mut blocks, own_tabs);
    if blocks.is_empty() {
        // Each side removed the blocks that the other side kept. A page always has a block.
        blocks.push(Block::new(BlockId::new(), String::new()));
    }
    Document::new(blocks)
}

/// The units of `document` by their ids.
fn by_id(document: &Document) -> HashMap<BlockId, Unit<'_>> {
    units(document).map(|unit| (unit[0].id(), unit)).collect()
}

/// The units of `document` that are new or not as in `base` and that `other` does not have. Also the
/// blocks above each of them, because a block needs its parent: a tab needs its tabs block.
fn changed(
    document: &Document,
    base: &HashMap<BlockId, Unit<'_>>,
    other: &HashMap<BlockId, Unit<'_>>,
) -> HashSet<BlockId> {
    let mut changed = HashSet::new();
    let mut above: Vec<&Block> = Vec::new();
    for unit in units(document) {
        let block = &unit[0];
        while above
            .last()
            .is_some_and(|last| last.depth() >= block.depth())
        {
            above.pop();
        }
        above.push(block);
        let id = block.id();
        if !other.contains_key(&id) && base.get(&id) != Some(&unit) {
            changed.extend(above.iter().map(|block| block.id()));
        }
    }
    changed
}

/// The block with the changes of both sides. With no `base`, both sides brought the same block back, each with its
/// own Undo, and possibly wrote in it: both texts stay. When one side made tabs of the block and the other side wrote in
/// it, the block keeps the text and the kind that shows it, thus the lines inside it stay inside it.
fn merge_block(base: Option<&Block>, mine: &Block, theirs: &Block) -> Block {
    let none = Block::new(mine.id(), String::new()).with_kind(theirs.kind(), theirs.depth());
    let base = base.unwrap_or(&none);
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
    let hides = kind.active_tab().is_some() && !text.text().is_empty();
    let kind = match hides {
        true if mine.kind().hides_text() => theirs.kind(),
        true => mine.kind(),
        false => kind,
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

#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tabs_tests;
#[cfg(test)]
mod tests;
