//! What: This file is responsible for the structure of a merged page. Each block gets a parent that can hold it.
//! Why: one side can move a table, tabs, or a parent, and the other side can add or remove a block near it. Then a
//! row is outside of its table, or a block is inside a table, where it does not show.
//! How: a row, a cell, and a tab go under the table, the row, or the tabs above them. Each other block goes one
//! level under the last block above it that is less deep and no part of a table. A block between two tabs goes
//! with its children to the place after the tabs. A tabs block with no tab goes, and a tab with no tabs block is a
//! paragraph. In a merge, a tab goes only to its own tabs block. In other tabs, it would take the lines after it out of
//! their tab.

use std::collections::HashMap;

use crate::{Block, BlockId, BlockKind};

/// Whether `block` is a row or a cell of a table.
pub(super) fn is_part(block: &Block) -> bool {
    block.kind() == BlockKind::TableRow || block.kind().is_cell()
}

/// The tabs block of each tab. When the first one is not above the tab, the second one counts.
pub(super) type OwnTabs<'a> = [&'a HashMap<BlockId, BlockId>; 2];

/// Repairs the depths and the tabs of `blocks`. `own_tabs` is there in a merge.
pub(super) fn repair(blocks: &mut Vec<Block>, own_tabs: Option<OwnTabs<'_>>) {
    // The old depth, the kind, and the id of the parents of the next block.
    let mut above: Vec<(u8, BlockKind, BlockId)> = Vec::new();
    for block in &mut *blocks {
        let (old, mut kind, id) = (block.depth(), block.kind(), block.id());
        let parent = |holds: &dyn Fn(u8, BlockKind) -> bool| {
            let mut above = above.iter();
            above.rposition(|&(depth, kind, _)| holds(depth, kind))
        };
        let is_tabs = |kind: BlockKind| kind.active_tab().is_some();
        let tabs = match own_tabs {
            _ if kind != BlockKind::Tab => None,
            Some(own_tabs) => own_tabs.iter().find_map(|own| {
                let is_own = |tabs| own.get(&id) == Some(&tabs);
                let mut above = above.iter();
                above.rposition(|&(_, kind, tabs)| is_tabs(kind) && is_own(tabs))
            }),
            None => parent(&|depth, kind| depth < old && is_tabs(kind))
                .or_else(|| parent(&|_, kind| is_tabs(kind))),
        };
        if kind == BlockKind::Tab && tabs.is_none() {
            kind = BlockKind::Paragraph;
        }
        let parent = match kind {
            BlockKind::TableRow => parent(&|_, kind| kind.table().is_some()),
            kind if kind.is_cell() => parent(&|_, kind| kind == BlockKind::TableRow),
            BlockKind::Tab => tabs,
            _ => parent(&|depth, kind| depth < old && !kind.is_table()),
        };
        above.truncate(parent.map_or(0, |at| at + 1));
        let depth = above.len() as u8;
        above.push((old, kind, id));
        if (depth, kind) != (old, block.kind()) {
            *block = block.clone().with_kind(kind, depth);
        }
    }
    for at in (0..blocks.len()).rev() {
        if blocks[at].kind().active_tab().is_none() {
            continue;
        }
        let depth = blocks[at].depth();
        let is_tab = |block: &Block| block.kind() == BlockKind::Tab;
        let inside = blocks[at + 1..].iter();
        let inside = inside.take_while(|block| block.depth() > depth).count();
        let mut parts = blocks[at + 1..=at + inside].iter();
        if inside > 0 && parts.all(|block| block.depth() > depth + 1 || is_tab(block)) {
            continue;
        }
        let (mut own, mut out) = (Vec::new(), Vec::new());
        let mut goes = false;
        for block in blocks.drain(at + 1..=at + inside) {
            if block.depth() == depth + 1 {
                goes = !is_tab(&block);
            }
            if goes {
                let (kind, depth) = (block.kind(), block.depth() - 1);
                out.push(block.with_kind(kind, depth));
            } else {
                own.push(block);
            }
        }
        let has_tab = !own.is_empty();
        own.append(&mut out);
        blocks.splice(at + 1..at + 1, own);
        if !has_tab {
            blocks.remove(at);
        }
    }
}
