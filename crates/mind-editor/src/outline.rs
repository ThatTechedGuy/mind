//! What: the rules of the depth of the blocks: the children of a block, and the legal indents.
//! Why: Tab, ⇧Tab, Enter, and later a drag of a block must obey the same rules, in the Mac app
//! and in the iPhone app.
//! How: the page is a flat list. The children of a block are the blocks after it that are
//! deeper. Two rules hold: a block is at most one level deeper than the block before it, thus
//! the first block has depth 0, and the children of a block go with it. `indent` gives an
//! `Op::Indent` for the block and its children only when the rules let it. `duplicate` and
//! `remove` copy and remove a block with its children, as the menu of the block handle does.

use crate::{Block, BlockId, Document, Op};

/// The index after the last child of block `index`: the first block after it that is not
/// deeper than it, or the end of the page.
pub fn children_end(document: &Document, index: usize) -> usize {
    let blocks = document.blocks();
    let depth = blocks[index].depth();
    let after = index + 1;
    blocks[after..]
        .iter()
        .position(|block| block.depth() <= depth)
        .map_or(blocks.len(), |found| after + found)
}

/// The op that moves block `index` and its children `by` levels deeper, or back for a
/// negative `by`. `None` when the rules do not let it: the block would be more than one level
/// deeper than the block before it, or a depth would go below 0.
pub fn indent(document: &Document, index: usize, by: i8) -> Option<Op> {
    let blocks = document.blocks();
    let depth = blocks[index].depth().checked_add_signed(by)?;
    let deepest = match index.checked_sub(1) {
        Some(before) => blocks[before].depth().saturating_add(1),
        None => 0,
    };
    let end = children_end(document, index);
    // A child must also stay in the range of a depth.
    let legal = by != 0
        && depth <= deepest
        && blocks[index..end]
            .iter()
            .all(|block| block.depth().checked_add_signed(by).is_some());
    legal.then(|| Op::Indent {
        block: blocks[index].id(),
        count: end - index,
        by,
    })
}

/// The op that puts a copy of block `index` and its children after its last child. Each copy
/// gets a new id. The copy has the depth of the block, thus the rules of the depth still hold.
pub fn duplicate(document: &Document, index: usize) -> Op {
    let end = children_end(document, index);
    let blocks = &document.blocks()[index..end];
    Op::InsertBlocks {
        after: Some(blocks[blocks.len() - 1].id()),
        blocks: blocks
            .iter()
            .map(|block| {
                Block::new(BlockId::new(), block.text().to_owned())
                    .with_kind(block.kind(), block.depth())
            })
            .collect(),
    }
}

/// The ops that remove block `index` and its children. The block after them is not deeper
/// than the block, thus the rules of the depth still hold. A page always has a block, thus
/// when they are all the blocks of the page, an empty paragraph comes first, after them.
pub fn remove(document: &Document, index: usize) -> Vec<Op> {
    let all = document.blocks();
    let end = children_end(document, index);
    let mut ops = Vec::new();
    if index == 0 && end == all.len() {
        ops.push(Op::InsertBlocks {
            after: Some(all[end - 1].id()),
            blocks: vec![Block::new(BlockId::new(), String::new())],
        });
    }
    ops.push(Op::RemoveBlocks {
        after: index.checked_sub(1).map(|before| all[before].id()),
        blocks: all[index..end].to_vec(),
    });
    ops
}
