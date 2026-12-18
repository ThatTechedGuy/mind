//! What: This file is responsible for a document. A document is the blocks of one page, in their
//! order on the page.
//! Why: the views draw a page and the database saves it as one list of blocks.
//! How: a `Vec` of blocks. A view draws only the blocks on the screen, thus a long document
//! costs only its memory. Each change is an `Op`, which `apply` does. The list is flat: the
//! depth of a block gives its indent, thus the views draw the list directly. A closed toggle
//! hides the deeper blocks after it, thus the searches for the next block of the caret skip
//! them.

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

    /// The index of the nearest block before block `index` that can hold the caret and shows.
    /// A divider cannot hold the caret, and the children of a closed toggle do not show, thus
    /// the caret goes past them. `index` can be the number of blocks, for the last such block.
    pub fn text_block_before(&self, index: usize) -> Option<usize> {
        // The block that the walk found, and the depth that its nearest parent has under. A
        // parent that hides its children takes the place of the block.
        let mut found = None;
        let mut parents_under = u8::MAX;
        for (at, block) in self.blocks[..index].iter().enumerate().rev() {
            let kind = block.kind();
            if found.is_none() {
                if kind.has_text() {
                    (found, parents_under) = (Some(at), block.depth());
                }
            } else if block.depth() < parents_under {
                parents_under = block.depth();
                if kind.hides_children() {
                    found = kind.has_text().then_some(at);
                }
            }
            // A block at the left edge has no parent, thus it shows.
            if found.is_some() && parents_under == 0 {
                break;
            }
        }
        found
    }

    /// The index of the nearest block after block `index` that can hold the caret and shows.
    /// Block `index` must show.
    pub fn text_block_after(&self, index: usize) -> Option<usize> {
        // The depth of the last block that hides its children: the deeper blocks after it are
        // its hidden children.
        let mut hidden_under: Option<u8> = None;
        for (at, block) in self.blocks.iter().enumerate().skip(index) {
            if hidden_under.is_some_and(|depth| block.depth() > depth) {
                continue;
            }
            if at > index && block.kind().has_text() {
                return Some(at);
            }
            hidden_under = block.kind().hides_children().then_some(block.depth());
        }
        None
    }

    /// The index of the block whose row shows block `index`: the block, or the first block
    /// before it that hides it, such as a closed toggle. A hidden block has no row, thus a
    /// caret, a selection, or a drop that comes to it goes to that block.
    pub fn shown_block(&self, index: usize) -> usize {
        // The walk goes back and looks only at the parents of the block: a parent is less deep
        // than all the blocks after it, up to the block. It stops at the left edge. The last
        // parent that it finds to hide its children is the first one on the page.
        let mut shown = index;
        let mut parents_under = self.blocks[index].depth();
        for (at, block) in self.blocks[..index].iter().enumerate().rev() {
            if parents_under == 0 {
                break;
            }
            if block.depth() < parents_under {
                parents_under = block.depth();
                if block.kind().hides_children() {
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
