//! What: This file is responsible for the smallest ops that turn a page into another one, such as the
//! page after a change from another program.
//! Why: a view, a caret, and the undo history follow ops. A caret in a block that stays must not move.
//! How: the blocks that `new` does not have go first. Then the blocks that come and the blocks that
//! move go to their places. The longest list of blocks that are in the same order in both pages does
//! not move. At the end, each block gets its kind, its depth, and the changed part of its text. A page
//! in a new order goes and comes again as a whole, because a move goes through all the page.

use std::collections::{HashMap, HashSet};

use super::{by_id, difference};
use crate::{Block, BlockId, Document, Op, replace};

/// The most blocks that move one by one. 200 moves in a page of 10,000 blocks take 3 ms.
const MOST_MOVES: usize = 200;

/// The ops that turn `document` into `new`. A block of both keeps its place and its id, and only the
/// changed part of its text goes and comes.
pub fn turn(document: &Document, new: &Document) -> Vec<Op> {
    if document == new {
        return Vec::new();
    }
    let new_of = by_id(new);
    let old = by_id(document);
    // `longest_in_order` reads only the blocks of both pages.
    let stays = longest_in_order(document, new);
    let both = old.keys().filter(|id| new_of.contains_key(id)).count();
    if both == 0 || both - stays.len() > MOST_MOVES {
        return replace(document, new);
    }
    let mut now = document.clone();
    let mut ops = Vec::new();
    let mut apply = |now: &mut Document, op: Op| {
        now.apply(&op);
        ops.push(op);
    };

    // The blocks that go, from the end. The blocks next to each other go in one op.
    let mut end = now.blocks().len();
    while end > 0 {
        let goes = |index: usize| !new_of.contains_key(&now.blocks()[index].id());
        if !goes(end - 1) {
            end -= 1;
            continue;
        }
        let start = (0..end).rev().take_while(|&index| goes(index)).last();
        let start = start.unwrap_or(end - 1);
        let op = Op::RemoveBlocks {
            after: before(&now, start),
            blocks: now.blocks()[start..end].to_vec(),
        };
        apply(&mut now, op);
        end = start;
    }

    // The blocks that come, and the blocks that move, from the top. Each one goes after the block that
    // is before it in `new`, thus the blocks in between are those that move later.
    let mut at = 0;
    while let Some(block) = new.blocks().get(at) {
        let (id, after) = (block.id(), before(new, at));
        let come = new.blocks()[at..].iter();
        let come = come.take_while(|block| !old.contains_key(&block.id()));
        let blocks: Vec<Block> = come.cloned().collect();
        at += blocks.len().max(1);
        if !blocks.is_empty() {
            apply(&mut now, Op::InsertBlocks { after, blocks });
        } else if !stays.contains(&id) {
            let from = before(&now, now.index_of(id).expect("the page has the block"));
            if from != after {
                let op = Op::MoveBlocks {
                    block: id,
                    count: 1,
                    from,
                    after,
                    by: 0,
                };
                apply(&mut now, op);
            }
        }
    }

    for (index, new) in new.blocks().iter().enumerate() {
        for op in turn_block(&now.blocks()[index], new) {
            apply(&mut now, op);
        }
    }
    ops
}

/// The id of the block before block `index`.
fn before(document: &Document, index: usize) -> Option<BlockId> {
    index
        .checked_sub(1)
        .map(|index| document.blocks()[index].id())
}

/// The most blocks of `document` that have the same order in `new`. The other blocks move around them.
fn longest_in_order(document: &Document, new: &Document) -> HashSet<BlockId> {
    let places = new.blocks().iter().enumerate();
    let places: HashMap<BlockId, usize> = places.map(|(index, b)| (b.id(), index)).collect();
    let ids = document.blocks().iter().map(Block::id);
    let (ids, order): (Vec<BlockId>, Vec<usize>) =
        ids.filter_map(|id| Some((id, *places.get(&id)?))).unzip();
    // `ends[n]` is the item with the smallest place that ends a list of `n + 1` items in order, and
    // `last` has the item before each item in its list.
    let (mut ends, mut last) = (Vec::<usize>::new(), vec![None; order.len()]);
    for (item, &place) in order.iter().enumerate() {
        let length = ends.partition_point(|&end| order[end] < place);
        last[item] = length.checked_sub(1).map(|before| ends[before]);
        match ends.get_mut(length) {
            Some(end) => *end = item,
            None => ends.push(item),
        }
    }
    let mut stays = HashSet::new();
    let mut item = ends.last().copied();
    while let Some(index) = item {
        stays.insert(ids[index]);
        item = last[index];
    }
    stays
}

/// The ops that turn `old` into `new`, which has the same id.
fn turn_block(old: &Block, new: &Block) -> Vec<Op> {
    let id = old.id();
    let mut ops = Vec::new();
    if old == new {
        return ops;
    }
    if old.kind() != new.kind() {
        ops.push(Op::SetKinds {
            block: id,
            from: vec![old.kind()],
            to: vec![new.kind()],
        });
    }
    if old.depth() != new.depth() {
        ops.push(Op::Indent {
            block: id,
            count: 1,
            by: (i16::from(new.depth()) - i16::from(old.depth())) as i8,
        });
    }
    let (goes, comes) = difference(old.text(), new.text());
    let mut spans = old.spans().clone();
    if !goes.is_empty() {
        ops.push(Op::DeleteText {
            block: id,
            at: goes.start,
            text: old.text()[goes.clone()].to_owned(),
            spans: spans.slice(goes.clone()),
        });
        spans.remove(goes.clone());
    }
    if !comes.is_empty() {
        let styles = new.spans().slice(comes.clone());
        spans.insert(comes.start, comes.len(), &styles);
        ops.push(Op::InsertText {
            block: id,
            at: comes.start,
            text: new.text()[comes].to_owned(),
            spans: styles,
        });
    }
    if spans != *new.spans() {
        ops.push(Op::SetStyles {
            block: id,
            from: [spans].into(),
            to: [new.spans().clone()].into(),
        });
    }
    ops
}
