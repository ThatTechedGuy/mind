//! What: This file is responsible for the rules of the depth of the blocks. It has the children of
//! a block and the legal indents and moves.
//! Why: Tab, ⇧Tab, Enter, a drag of a block, and the keys of a block selection must obey the
//! same rules, in the Mac app and in the iPhone app.
//! How: the page is a flat list. The children of a block are the blocks after it that are
//! deeper. Two rules hold: a block is at most one level deeper than the block before it, thus
//! the first block has depth 0, and the children of a block go with it. `duplicate` copies one
//! block with its children. The other functions take a range of blocks that holds the children
//! of each of its blocks: one block with its children (`with_children`), or the range of a
//! `BlockSelection`. `blocks_of` chooses between the two. `indent` gives an `Op::Indent` only when the rules let it, and `remove`
//! removes the blocks. `drop_depths` gives the legal depths for a drag at a place, `move_to`
//! gives the `Op::MoveBlocks` of the drag, and `move_step` moves the blocks past the block
//! above or below, as ⇧⌘↑ and ⇧⌘↓ do. A drop goes after the hidden children of a closed
//! toggle, and not into them, thus the blocks that move stay on the screen. An indent or a move
//! never puts a block one level under a block that hides its children, thus a line of a tab
//! does not become a tab. A table stays whole: a row or a cell never moves alone, and no other
//! block goes into a table. The other rules do not look at the kind of a block, thus the hidden
//! children move with their toggle.

use std::ops::{Range, RangeInclusive};

use crate::{Block, BlockId, BlockKind, BlockSelection, Document, Op};

/// Block `index` and its children.
pub fn with_children(document: &Document, index: usize) -> Range<usize> {
    index..document.children_end(index)
}

/// The blocks that an action on block `index` changes: the blocks of `selection` when block `index`
/// is one of them, or else block `index` and its children.
pub fn blocks_of(
    document: &Document,
    selection: Option<BlockSelection>,
    index: usize,
) -> Range<usize> {
    selection
        .map(|selection| selection.range(document))
        .filter(|range| range.contains(&index))
        .unwrap_or_else(|| with_children(document, index))
}

/// True when a block at `depth` at gap `at` is a child of a block that hides its children, or
/// of a part of a table, one level under it. Such a block never shows, under a tabs block it is
/// a tab, and in a table it breaks the rows. The walk skips `moved`, the blocks that a move takes
/// away.
fn under_hiding_parent(document: &Document, at: usize, depth: u8, moved: Range<usize>) -> bool {
    document.blocks()[..at]
        .iter()
        .enumerate()
        .rev()
        .filter(|(index, _)| !moved.contains(index))
        .find(|(_, block)| block.depth() < depth)
        .is_some_and(|(_, parent)| parent.kind().hides_children() || parent.kind().is_table())
}

/// True when block `index` is a row or a cell of a table. Only the rules of a table move it.
fn in_table(document: &Document, index: usize) -> bool {
    matches!(
        document.blocks().get(index).map(Block::kind),
        Some(BlockKind::TableRow | BlockKind::TableCell { .. })
    )
}

/// The op that moves `blocks` `by` levels deeper, or back for a negative `by`. `None` when the
/// rules do not let it: the first block would be more than one level deeper than the block
/// before it, a depth would go below 0, the first block would go under a block that hides its
/// children, such as out of a tab into the row of the tab names, or into a table, or the first
/// block is a row or a cell of a table.
pub fn indent(document: &Document, blocks: Range<usize>, by: i8) -> Option<Op> {
    let all = document.blocks();
    let depth = all[blocks.start].depth().checked_add_signed(by)?;
    let deepest = match blocks.start.checked_sub(1) {
        Some(before) => all[before].depth().saturating_add(1),
        None => 0,
    };
    // Each block must also stay in the range of a depth.
    let legal = by != 0
        && !in_table(document, blocks.start)
        && depth <= deepest
        && all[blocks.clone()]
            .iter()
            .all(|block| block.depth().checked_add_signed(by).is_some());
    let legal = legal && !under_hiding_parent(document, blocks.start, depth, 0..0);
    // The blocks can end with a table, whose last block is a cell two levels under it. Then the
    // block after them must not become a row of the table.
    let table = in_table(document, blocks.end - 1).then(|| all[blocks.end - 1].depth() - 2);
    let legal = legal
        && table.is_none_or(|table| {
            all.get(blocks.end)
                .is_none_or(|next| i16::from(next.depth()) <= i16::from(table) + i16::from(by))
        });
    legal.then(|| Op::Indent {
        block: all[blocks.start].id(),
        count: blocks.len(),
        by,
    })
}

/// The op that puts a copy of block `index` and its children after its last child. Each copy
/// gets a new id and keeps the styles of its text. The copy has the depth of the block, thus
/// the rules of the depth still hold.
pub fn duplicate(document: &Document, index: usize) -> Op {
    copy_below(document, with_children(document, index))
}

/// The op that puts a copy of `blocks`, whole blocks with their children, after the last of
/// them, as `duplicate` does for one block.
pub(super) fn copy_below(document: &Document, blocks: Range<usize>) -> Op {
    let blocks = &document.blocks()[blocks];
    Op::InsertBlocks {
        after: Some(blocks[blocks.len() - 1].id()),
        blocks: blocks
            .iter()
            .map(|block| {
                Block::new(BlockId::new(), block.text().to_owned())
                    .with_spans(block.spans().clone())
                    .with_kind(block.kind(), block.depth())
            })
            .collect(),
    }
}

/// The ops that remove `blocks`. The block after them is not deeper than the first of them,
/// thus the rules of the depth still hold. A page always has a block, thus when they are all
/// the blocks of the page, an empty paragraph comes first, after them.
pub fn remove(document: &Document, blocks: Range<usize>) -> Vec<Op> {
    let all = document.blocks();
    let mut ops = Vec::new();
    if blocks == (0..all.len()) {
        ops.push(Op::InsertBlocks {
            after: Some(all[blocks.end - 1].id()),
            blocks: vec![Block::new(BlockId::new(), String::new())],
        });
    }
    ops.push(Op::RemoveBlocks {
        after: blocks.start.checked_sub(1).map(|before| all[before].id()),
        blocks: all[blocks].to_vec(),
    });
    ops
}

/// The depths that the first of `blocks` can get at gap `at`: the place before block `at`, or
/// the end of the page when `at` is the number of blocks. A gap in the blocks is their own
/// place. The first block is at most one level deeper than the block before the gap. The
/// least deep of `blocks` is not less deep than the block after the gap, thus it does not take
/// that block as a child. When the row above the gap hides its children, such as a closed
/// toggle, the first block is at most at the depth of that row, thus it does not go into the
/// hidden blocks. `None` when no depth obeys the rules, such as for blocks at many depths at
/// the top of the page, for a row or a cell of a table, and for a gap in a table.
pub fn drop_depths(
    document: &Document,
    blocks: Range<usize>,
    at: usize,
) -> Option<RangeInclusive<u8>> {
    let all = document.blocks();
    let (before, after) = match (blocks.start..=blocks.end).contains(&at) {
        true => (blocks.start.checked_sub(1), blocks.end),
        false => (at.checked_sub(1), at),
    };
    if in_table(document, blocks.start) || in_table(document, after) {
        return None;
    }
    let first = all[blocks.start].depth();
    let least = all[blocks].iter().map(Block::depth).min().unwrap_or(first);
    let deepest = before.map_or(0, |before| {
        let row = &all[document.shown_block(before)];
        match row.kind() {
            // The gap is after a table: the blocks go next to the table, not into it.
            BlockKind::TableRow => row.depth() - 1,
            kind => row.depth().saturating_add(u8::from(!kind.hides_children())),
        }
    });
    let after = all.get(after).map_or(0, Block::depth);
    let lowest = after.checked_add(first - least)?;
    (lowest <= deepest).then_some(lowest..=deepest)
}

/// The op that moves `blocks` to gap `at`, with the first of them at `depth`, as a drag does.
/// The other blocks keep their depth relative to the first. `None` when `drop_depths` does not
/// have `depth`, when the first block would go under a block that hides its children, such as
/// a tab, or when the blocks stay as they are.
pub fn move_to(document: &Document, blocks: Range<usize>, at: usize, depth: u8) -> Option<Op> {
    let all = document.blocks();
    if !drop_depths(document, blocks.clone(), at)?.contains(&depth) {
        return None;
    }
    let by = i8::try_from(i16::from(depth) - i16::from(all[blocks.start].depth())).ok()?;
    let same_place = (blocks.start..=blocks.end).contains(&at);
    let fits = all[blocks.clone()]
        .iter()
        .all(|block| block.depth().checked_add_signed(by).is_some());
    let before = |at: usize| at.checked_sub(1).map(|before| all[before].id());
    let hidden = under_hiding_parent(document, at, depth, blocks.clone());
    (fits && !hidden && !(same_place && by == 0)).then(|| Op::MoveBlocks {
        block: all[blocks.start].id(),
        count: blocks.len(),
        from: before(blocks.start),
        after: before(if same_place { blocks.start } else { at }),
        by,
    })
}

/// The op that moves `blocks` up past the block above them, or with `down`, past the block
/// below them with its children, as ⇧⌘↑ and ⇧⌘↓ do. Up, the block above is the nearest block
/// that is not deeper than the first of `blocks`, thus the blocks go past a whole block with
/// its children, or out of their parent. The first block keeps its depth when the rules let
/// it, or else gets the nearest legal depth. `None` at the top or the end of the page.
pub fn move_step(document: &Document, blocks: Range<usize>, down: bool) -> Option<Op> {
    let all = document.blocks();
    let depth = all[blocks.start].depth();
    let at = match down {
        true => (blocks.end < all.len()).then(|| document.children_end(blocks.end))?,
        false => all[..blocks.start]
            .iter()
            .rposition(|block| block.depth() <= depth)?,
    };
    let legal = drop_depths(document, blocks.clone(), at)?;
    move_to(
        document,
        blocks,
        at,
        depth.clamp(*legal.start(), *legal.end()),
    )
}
