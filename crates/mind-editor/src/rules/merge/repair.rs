//! What: This file is responsible for the structure of a merged page. It takes a block out of a table or of a tabs
//! block when it is not a part of it.
//! Why: one side can move a table or tabs, and the other side can change the depth of a block near it. Then the
//! block is inside the table, where it does not show.
//! How: the block goes with its children to the place after the table or the tabs, at their depth. A tabs block
//! with no tab goes.

use crate::{Block, BlockKind};

/// Whether `block` is a row or a cell of a table.
pub(super) fn is_part(block: &Block) -> bool {
    block.kind() == BlockKind::TableRow || block.kind().is_cell()
}

/// Repairs the tables and the tabs of `blocks`.
pub(super) fn repair(blocks: &mut Vec<Block>) {
    for at in (0..blocks.len()).rev() {
        let (is_tabs, depth) = (blocks[at].kind().active_tab().is_some(), blocks[at].depth());
        if !is_tabs && blocks[at].kind().table().is_none() {
            continue;
        }
        let inside = blocks[at + 1..].iter();
        let inside = inside.take_while(|block| block.depth() > depth).count();
        // The depth of the last part of the table or the tabs, or of the last block that goes out.
        let (mut top, mut goes) = (u8::MAX, false);
        let goes: Vec<bool> = blocks[at + 1..=at + inside]
            .iter()
            .map(|block| {
                if is_tabs && block.depth() <= top {
                    (top, goes) = (block.depth(), block.kind() != BlockKind::Tab);
                } else if !is_tabs {
                    goes |= !is_part(block);
                }
                goes
            })
            .collect();
        if goes.contains(&true) {
            let (mut own, mut out) = (Vec::new(), Vec::new());
            let mut from = u8::MAX;
            for (block, goes) in blocks.drain(at + 1..=at + inside).zip(goes) {
                if !goes {
                    own.push(block);
                    continue;
                }
                from = from.min(block.depth());
                let (kind, new) = (block.kind(), depth + (block.depth() - from));
                out.push(block.with_kind(kind, new));
            }
            own.append(&mut out);
            blocks.splice(at + 1..at + 1, own);
        }
        let has_tab = blocks
            .get(at + 1)
            .is_some_and(|next| next.kind() == BlockKind::Tab && next.depth() > depth);
        if is_tabs && !has_tab {
            blocks.remove(at);
        }
    }
}
