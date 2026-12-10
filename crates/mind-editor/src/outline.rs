//! What: the rules of the depth of the blocks: the children of a block, and the legal indents.
//! Why: Tab, ⇧Tab, Enter, and later a drag of a block must obey the same rules, in the Mac app
//! and in the iPhone app.
//! How: the page is a flat list. The children of a block are the blocks after it that are
//! deeper. Two rules hold: a block is at most one level deeper than the block before it, thus
//! the first block has depth 0, and the children of a block go with it. `indent` gives an
//! `Op::Indent` for the block and its children only when the rules let it.

use crate::{Document, Op};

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
