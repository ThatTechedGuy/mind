//! What: This file is responsible for a document. A document is the blocks of one page, in their
//! order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. Each change is an `Op`, which `apply` does. The list is flat: the
//! depth of a block gives its indent, thus the views draw the list directly. A closed toggle
//! hides the deeper blocks after it, and a tabs block hides its tabs and the blocks of each tab
//! that is not active. `shown_children` gives the part of the children that shows, thus the
//! searches for the next block of the caret skip the hidden blocks.

use std::ops::Range;

use crate::{Block, BlockId, BlockKind, Op};

/// The blocks of one page, in their order on the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    blocks: Vec<Block>,
}

impl Document {
    /// Makes a document from its blocks, in their order on the page.
    pub fn new(blocks: Vec<Block>) -> Self {
        Self { blocks }
    }

    /// The blocks, in their order on the page.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The index of the block with this id, when the document has it.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|block| block.id() == id)
    }

    /// The index after the last child of block `index`: the first block after it that is not
    /// deeper than it, or the end of the page.
    pub fn children_end(&self, index: usize) -> usize {
        let depth = self.blocks[index].depth();
        let after = index + 1;
        self.blocks[after..]
            .iter()
            .position(|block| block.depth() <= depth)
            .map_or(self.blocks.len(), |found| after + found)
    }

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
            at = row;
        }
        None
    }

    /// The index of the nearest block after block `index` that can hold the caret and shows.
    /// Block `index` must show.
    pub fn text_block_after(&self, index: usize) -> Option<usize> {
        let mut at = self.next_shown(index)?;
        while !self.blocks[at].kind().has_text() {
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

    /// The number that each block shows, by the index of the block: from 1 for a numbered
    /// item, and 0 for the other blocks. The count goes over the numbered items at the same
    /// depth and skips their children, thus each level of a list has its own numbers. A block
    /// of another kind at the same depth, or a block at a smaller depth, starts the count
    /// again. One pass over the page, thus a view calls it one time after an edit.
    pub fn list_numbers(&self) -> Vec<usize> {
        // The last number at each depth, in the list of the current block.
        let mut counts: Vec<usize> = Vec::new();
        self.blocks
            .iter()
            .map(|block| {
                let depth = usize::from(block.depth());
                counts.resize(depth + 1, 0);
                counts[depth] = match block.kind() == BlockKind::NumberedItem {
                    true => counts[depth] + 1,
                    false => 0,
                };
                counts[depth]
            })
            .collect()
    }

    /// The index that the first block of `Op::MoveBlocks` had before the op, when the op moved
    /// `count` blocks from the place after block `from` to index `block`. `self` is the document
    /// after the op. A view that gets the op after the document did it needs the old place.
    ///
    /// # Panics
    ///
    /// When the document does not have block `from`.
    pub fn index_before_move(&self, from: Option<BlockId>, block: usize, count: usize) -> usize {
        let Some(from) = from else {
            return 0;
        };
        let at = self
            .index_of(from)
            .expect("the document has the block of the op");
        // Block `from` is now before the blocks that moved, or after them.
        match at < block {
            true => at + 1,
            false => at + 1 - count,
        }
    }

    /// Does `op`, and returns the index of the block that it changed. For whole blocks that
    /// come, go, or move, it is the index of the first of them at their new place.
    ///
    /// # Panics
    ///
    /// When the document does not have the block of the op, or the offset of the op is not at a
    /// character boundary of the text, or the block after a joined block is not `second`, or
    /// the page has fewer blocks than a change of kinds or styles, an indent, or a move names, or an
    /// indent or a move takes a depth out of the range of `u8`, or the blocks to add, remove, or
    /// move are not after `after` or `from`.
    /// The editor makes each op from this document, thus a panic is an error in the editor.
    pub fn apply(&mut self, op: &Op) -> usize {
        let found = |id| {
            self.index_of(id)
                .expect("the document has the block of the op")
        };
        if let Op::InsertBlocks { after, blocks } = op {
            let index = after.map_or(0, |after| found(after) + 1);
            self.blocks.splice(index..index, blocks.iter().cloned());
            return index;
        }
        if let Op::MoveBlocks {
            block,
            count,
            from,
            after,
            by,
        } = op
        {
            let index = found(*block);
            debug_assert_eq!(*from, index.checked_sub(1).map(|i| self.blocks[i].id()));
            let mut moved: Vec<Block> = self.blocks.drain(index..index + count).collect();
            for block in &mut moved {
                block.depth = block
                    .depth
                    .checked_add_signed(*by)
                    .expect("a move keeps each depth in the range of u8");
            }
            let at = after.map_or(0, |after| {
                self.index_of(after)
                    .expect("the document has the block of the op")
                    + 1
            });
            self.blocks.splice(at..at, moved);
            return at;
        }
        let index = found(op.block());
        match op {
            Op::InsertText {
                at,
                text: new,
                spans: styles,
                ..
            } => {
                let Block { text, spans, .. } = &mut self.blocks[index];
                text.insert_str(*at, new);
                spans.insert(*at, new.len(), styles);
            }
            Op::DeleteText {
                at,
                text: old,
                spans: styles,
                ..
            } => {
                let Block { text, spans, .. } = &mut self.blocks[index];
                let range = *at..*at + old.len();
                debug_assert_eq!(&text[range.clone()], old);
                debug_assert_eq!(spans.slice(range.clone()), styles.slice(0..old.len()));
                text.replace_range(range.clone(), "");
                spans.remove(range);
            }
            Op::SplitBlock {
                at,
                new,
                kind,
                depth,
                ..
            } => {
                let Block { text, spans, .. } = &mut self.blocks[index];
                let rest = text.split_off(*at);
                let styles = spans.split_off(*at);
                let block = Block::new(*new, rest)
                    .with_spans(styles)
                    .with_kind(*kind, *depth);
                self.blocks.insert(index + 1, block);
            }
            Op::JoinBlocks { second: id, .. } => {
                let second = self.blocks.remove(index + 1);
                debug_assert_eq!(second.id(), *id);
                let first = &mut self.blocks[index];
                first
                    .spans
                    .append(first.text.len(), second.spans(), second.text().len());
                first.text.push_str(second.text());
            }
            Op::SetKinds { from, to, .. } => {
                for (block, (old, new)) in self.blocks[index..index + to.len()]
                    .iter_mut()
                    .zip(from.iter().zip(to))
                {
                    debug_assert_eq!(block.kind, *old);
                    block.kind = *new;
                }
            }
            Op::SetStyles { from, to, .. } => {
                for (block, (old, new)) in self.blocks[index..index + to.len()]
                    .iter_mut()
                    .zip(from.iter().zip(to.iter()))
                {
                    debug_assert_eq!(block.spans, *old);
                    block.spans = new.clone();
                }
            }
            Op::Indent { count, by, .. } => {
                for block in &mut self.blocks[index..index + count] {
                    block.depth = block
                        .depth
                        .checked_add_signed(*by)
                        .expect("an indent keeps each depth in the range of u8");
                }
            }
            Op::RemoveBlocks { after, blocks } => {
                debug_assert_eq!(*after, index.checked_sub(1).map(|i| self.blocks[i].id()));
                let removed = self.blocks.drain(index..index + blocks.len());
                debug_assert!(removed.eq(blocks.iter().cloned()));
            }
            Op::InsertBlocks { .. } | Op::MoveBlocks { .. } => {
                unreachable!("an insert and a move returned above")
            }
        }
        index
    }
}
