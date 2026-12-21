//! What: This file is responsible for each change of a document. A change is an `Op`, and `apply`
//! does it.
//! Why: the editor, undo, and the other views of a note all change a document with the same
//! ops, thus one function does each op in one way.
//! How: one `match` over the ops, with no `_` arm. An insert and a move of whole blocks splice
//! the list. A change of a column is in `columns`, and a new order of the children is in
//! `reorder`. The other ops change the blocks at the index
//! of the block of the op.

use super::Document;
use crate::{Block, Op};

impl Document {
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
        let index = self.apply_op(op);
        // The next op of the same action is often on a block near this one.
        self.near = index;
        index
    }

    /// Does `op` as `apply` says.
    fn apply_op(&mut self, op: &Op) -> usize {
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
            Op::InsertColumn { at, cells, .. } => self.change_column(index, *at, cells, true),
            Op::RemoveColumn { at, cells, .. } => self.change_column(index, *at, cells, false),
            Op::MoveColumn { from, to, .. } => self.move_column(index, *from, *to),
            Op::ReorderChildren { order, .. } => self.reorder_children(index, order),
            Op::InsertBlocks { .. } | Op::MoveBlocks { .. } => {
                unreachable!("an insert and a move returned above")
            }
        }
        index
    }
}
