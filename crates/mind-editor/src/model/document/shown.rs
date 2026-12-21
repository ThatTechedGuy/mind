//! What: This file is responsible for the blocks of a document that show. A closed toggle hides
//! its children, and a tabs block hides its tabs and the blocks of each tab that is not active.
//! Why: the searches for the next block of the caret, the rows of the views, and the rules of
//! the keys must skip the same hidden blocks.
//! How: methods of `Document`. `shown_children` gives the part of the children of a block that
//! shows. The walks of the caret use it, and `shown_block` gives the row that shows a block. A
//! row of a table hides its cells from the rows of the list, but it draws them, thus the walks
//! of the caret go into them.

use std::ops::Range;

use super::Document;
use crate::BlockKind;

impl Document {
    /// The indexes of the tabs of block `index`: its children one level deeper than it. A tabs
    /// block shows their texts as the names of its tabs.
    pub fn tabs(&self, index: usize) -> Vec<usize> {
        let depth = self.blocks[index].depth() + 1;
        self.blocks[index + 1..self.children_end(index)]
            .iter()
            .enumerate()
            .filter(|(_, block)| block.depth() == depth)
            .map(|(at, _)| index + 1 + at)
            .collect()
    }

    /// The index of the active tab of tabs block `index`. An index after the last tab gives
    /// the last tab. `None` for a block that is not a tabs block, or that has no tab.
    pub fn active_tab(&self, index: usize) -> Option<usize> {
        let active = self.blocks[index].kind().active_tab()?;
        let tabs = self.tabs(index);
        tabs.get(active).or(tabs.last()).copied()
    }

    /// The children of block `index` that show while it shows. All its children, but a closed
    /// toggle shows none of them, and a tabs block shows only the blocks of its active tab. An
    /// empty range starts at the end of the children, thus a walk goes on from there.
    pub fn shown_children(&self, index: usize) -> Range<usize> {
        let end = self.children_end(index);
        if !self.blocks[index].kind().hides_children() {
            return index + 1..end;
        }
        match self
            .active_tab(index)
            .map(|tab| tab + 1..self.children_end(tab))
        {
            Some(part) if !part.is_empty() => part,
            _ => end..end,
        }
    }

    /// The index of the next block after block `index` that shows. Block `index` can be hidden.
    pub fn next_shown(&self, index: usize) -> Option<usize> {
        let mut at = match self.blocks[index].kind().hides_children() {
            true => self.shown_children(index).start,
            false => index + 1,
        };
        // After the blocks of an active tab come the other tabs. The walk goes past them, to
        // the end of the blocks that their tabs block hides.
        while at < self.blocks.len() {
            let row = self.shown_block(at);
            if row == at {
                return Some(at);
            }
            at = self.children_end(row);
        }
        None
    }

    /// The index of the nearest block before block `index` that can hold the caret and shows.
    /// A divider cannot hold the caret, and the children of a closed toggle do not show, thus
    /// the caret goes past them. `index` can be the number of blocks, for the last such block.
    pub fn text_block_before(&self, index: usize) -> Option<usize> {
        let mut at = index;
        while let Some(before) = at.checked_sub(1) {
            let row = self.shown_block(before);
            // A hidden block after the blocks of an active tab: the row above is in that tab.
            let part = self.shown_children(row);
            if row != before && !part.is_empty() && before >= part.end {
                at = part.end;
                continue;
            }
            if self.blocks[row].kind().has_text() {
                return Some(row);
            }
            // A row of a table that shows also shows its cells, thus the caret goes into its
            // last cell.
            if self.blocks[row].kind() == BlockKind::TableRow && before > row {
                return Some(before);
            }
            at = row;
        }
        None
    }

    /// The index of the nearest block after block `index` that can hold the caret and shows.
    /// Block `index` must show, or be a cell of a row that shows. The cells of a table come in
    /// the order of reading: the next cell of the row, then the first cell of the next row.
    pub fn text_block_after(&self, index: usize) -> Option<usize> {
        let is_cell = |at: usize| {
            self.blocks
                .get(at)
                .is_some_and(|block| block.kind() == BlockKind::TableCell)
        };
        if self.blocks[index].kind() == BlockKind::TableCell && is_cell(index + 1) {
            return Some(index + 1);
        }
        let mut at = self.next_shown(index)?;
        while !self.blocks[at].kind().has_text() {
            if self.blocks[at].kind() == BlockKind::TableRow && is_cell(at + 1) {
                return Some(at + 1);
            }
            at = self.next_shown(at)?;
        }
        Some(at)
    }

    /// The index of the block whose row shows block `index`: the block, or the first block
    /// before it that hides it, such as a closed toggle, or a tabs block for a tab and for the
    /// blocks of a tab that is not active. A hidden block has no row, thus a caret, a
    /// selection, or a drop that comes to it goes to that block.
    pub fn shown_block(&self, index: usize) -> usize {
        // The walk goes back and looks only at the parents of the block: a parent is less deep
        // than all the blocks after it, up to the block. It stops at the left edge. The last
        // parent that it finds to hide the block is the first one on the page.
        let mut shown = index;
        let mut parents_under = self.blocks[index].depth();
        for (at, block) in self.blocks[..index].iter().enumerate().rev() {
            if parents_under == 0 {
                break;
            }
            if block.depth() < parents_under {
                parents_under = block.depth();
                if block.kind().hides_children() && !self.shown_children(at).contains(&index) {
                    shown = at;
                }
            }
        }
        shown
    }
}
