//! What: This file is responsible for an operation. An operation is one change to the text or to
//! the kinds of the blocks of a document.
//! Why: each edit must go to the screen, to the database, and later to undo and to sync. One
//! value for each edit gives all of them the same change, and the block that it changed.
//! How: an `Op` names its block by id, thus it stays correct when other blocks move. Offsets
//! are UTF-8 byte offsets in the text of the block, at character boundaries. An insert and a
//! delete of text hold the styles of the text, thus an undo gives back bold text in bold. A
//! split moves the styles after the cut into the new block, and a join puts them back. A split
//! and a join keep the id, the kind, and the depth of the second block, thus each is the exact
//! undo of the other. An op on many blocks names the first block and holds one value for each
//! block, thus the document finds them with one search. An op that adds or removes whole
//! blocks holds the blocks and the id of the block before them, thus each is the exact undo
//! of the other. A move names the block before the old place and the block before the new
//! place, thus its undo is the same move back. A new column and a removed column name the
//! table and hold one cell for each row, thus each is the exact undo of the other. A moved
//! column names its old and its new place, thus its undo is the same move back. A new order
//! of the children of a block, such as a sort of the rows of a table, holds the place of each
//! child, and its undo holds the opposite places.

use std::sync::Arc;

use crate::{Block, BlockId, BlockKind, Document, Spans};

/// One change to the text or to the kinds of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Puts `text` with the styles `spans` into the block at byte `at`.
    InsertText {
        /// The block that changes.
        block: BlockId,
        /// The byte offset in the text of the block.
        at: usize,
        /// The new text. It has line breaks only in a code block.
        text: String,
        /// The styles of the new text, with offsets from the start of `text`.
        spans: Spans,
    },
    /// Removes `text` from the block at byte `at`. The op keeps the text that it removes and its
    /// styles, thus an undo can put them back.
    DeleteText {
        /// The block that changes.
        block: BlockId,
        /// The byte offset in the text of the block.
        at: usize,
        /// The text that goes. The block has this text at `at`.
        text: String,
        /// The styles of the text that goes, with offsets from the start of `text`.
        spans: Spans,
    },
    /// Cuts the block at byte `at`. The text after `at` and its styles go into a new block
    /// `new`, which comes after the block and has `kind` and `depth`.
    SplitBlock {
        /// The block that is cut. It keeps its id, its kind, and the text before `at`.
        block: BlockId,
        /// The byte offset of the cut.
        at: usize,
        /// The id of the new block.
        new: BlockId,
        /// The kind of the new block.
        kind: BlockKind,
        /// The depth of the new block.
        depth: u8,
    },
    /// Puts the text of block `second` and its styles at the end of block `block`, and removes
    /// `second`. The op keeps the kind and the depth of `second`, thus it is the exact undo of a
    /// split.
    JoinBlocks {
        /// The first block. It keeps its id and its kind, and gets the text of the second
        /// block.
        block: BlockId,
        /// The length of the text of the first block before the join.
        at: usize,
        /// The block after it, which goes.
        second: BlockId,
        /// The kind of `second`.
        kind: BlockKind,
        /// The depth of `second`.
        depth: u8,
    },
    /// Changes the kinds of `to.len()` blocks, from block `block` down the page. The op keeps
    /// the old kinds, thus its undo is the same op with `from` and `to` changed over. A click
    /// on a checkbox is also this op, because the kind of a to-do holds its checked state.
    SetKinds {
        /// The first block that changes.
        block: BlockId,
        /// The kind of each block before the op. It has as many kinds as `to`.
        from: Vec<BlockKind>,
        /// The kind of each block after the op, in the order of the page.
        to: Vec<BlockKind>,
    },
    /// Changes the styles of the text of `to.len()` blocks, from block `block` down the page,
    /// as ⌘B does. The op keeps the old styles, thus its undo is the same op with `from` and
    /// `to` changed over. The text does not change.
    SetStyles {
        /// The first block that changes.
        block: BlockId,
        /// The styles of each block before the op. It has as many lists as `to`. The lists are
        /// shared, thus a copy of the op for undo or for the views costs no copy of them.
        from: Arc<[Spans]>,
        /// The styles of each block after the op, in the order of the page.
        to: Arc<[Spans]>,
    },
    /// Changes the depth of `count` blocks, from block `block` down the page, by `by` levels.
    /// Tab and ⇧Tab move a block with its children, thus all of them change by the same
    /// number. Its undo is the same op with the opposite number.
    Indent {
        /// The first block that changes.
        block: BlockId,
        /// The number of blocks that change: the block and its children.
        count: usize,
        /// The levels to add to each depth. A negative number moves the blocks back.
        by: i8,
    },
    /// Puts whole `blocks` into the page after block `after`, or at the top for `None`. A
    /// duplicate of a block with its children is this op, and so is the undo of a delete.
    InsertBlocks {
        /// The block before the new blocks, or `None` for the top of the page.
        after: Option<BlockId>,
        /// The new blocks, in the order of the page. It has one block or more.
        blocks: Vec<Block>,
    },
    /// Removes whole `blocks`, which come after block `after`, or at the top for `None`. The op
    /// keeps the blocks, thus its undo puts them back with their ids, kinds, and depths.
    RemoveBlocks {
        /// The block before the blocks that go, or `None` for the top of the page.
        after: Option<BlockId>,
        /// The blocks that go, in the order of the page. It has one block or more.
        blocks: Vec<Block>,
    },
    /// Moves `count` blocks, from block `block` down the page, to the place after block
    /// `after`, or to the top for `None`, and changes the depth of each by `by` levels. A drag
    /// of a block moves it with its children, thus the children stay deeper than it. Its undo
    /// is the same op from `after` back to `from`, with the opposite number.
    MoveBlocks {
        /// The first block that moves.
        block: BlockId,
        /// The number of blocks that move: the block and its children.
        count: usize,
        /// The block before the blocks at the old place, or `None` for the top of the page.
        from: Option<BlockId>,
        /// The block before the blocks at the new place, or `None` for the top of the page.
        /// It is not one of the blocks that move.
        after: Option<BlockId>,
        /// The levels to add to each depth. A negative number moves the blocks back.
        by: i8,
    },
    /// Puts one cell into each row of table `table`, at column `at`: the cell comes after the
    /// first `at` cells of its row. A new column is one op, thus the page changes in one pass.
    InsertColumn {
        /// The table block.
        table: BlockId,
        /// The column of the new cells. Each row has at least `at` cells.
        at: usize,
        /// The new cells, one for each row, in the order of the rows.
        cells: Vec<Block>,
    },
    /// Removes the cell at column `at` from each row of table `table`. The op keeps the cells,
    /// thus its undo puts them back with their ids and text.
    RemoveColumn {
        /// The table block.
        table: BlockId,
        /// The column of the cells that go. Each row has more than `at` cells.
        at: usize,
        /// The cells that go, one for each row, in the order of the rows.
        cells: Vec<Block>,
    },
    /// Moves the cell at column `from` of each row of table `table` to column `to`. The cells
    /// between the two columns move one place to fill the gap. It is one op, thus the page
    /// changes in one pass. Its undo is the same op from `to` back to `from`.
    MoveColumn {
        /// The table block.
        table: BlockId,
        /// The old column of the cells. Each row has more than `from` cells.
        from: usize,
        /// The new column of the cells. Each row has more than `to` cells.
        to: usize,
    },
    /// Puts the children of block `parent` in a new order, each with its blocks that are
    /// deeper: a sort of the rows of a table. It is one op, thus the page changes in one pass.
    /// Its undo is the same op with the opposite places.
    ReorderChildren {
        /// The block of the children, such as a table block.
        parent: BlockId,
        /// The old child that is at each new place: the child at place `new` was the child
        /// `order[new]`. It has one number for each child, and each number once.
        order: Vec<usize>,
    },
}

impl Op {
    /// The block that the op changes. A join also removes the block after it, a split also
    /// makes one, and a change of kinds can also change the blocks after it. For whole blocks
    /// that come or go, it is the first of them.
    pub fn block(&self) -> BlockId {
        match self {
            Self::InsertText { block, .. }
            | Self::DeleteText { block, .. }
            | Self::SplitBlock { block, .. }
            | Self::JoinBlocks { block, .. }
            | Self::SetKinds { block, .. }
            | Self::SetStyles { block, .. }
            | Self::Indent { block, .. }
            | Self::MoveBlocks { block, .. } => *block,
            Self::InsertBlocks { blocks, .. } | Self::RemoveBlocks { blocks, .. } => blocks[0].id(),
            Self::InsertColumn { table, .. }
            | Self::RemoveColumn { table, .. }
            | Self::MoveColumn { table, .. } => *table,
            Self::ReorderChildren { parent, .. } => *parent,
        }
    }

    /// Whether the op changes the words of a block or removes a block, such as typing or a cut. `document` is
    /// the document after the op. A split or a join changes words only when words move: Enter at the end of a
    /// line, or Backspace that joins an empty line, keeps them. A move, a new kind, a new style, or an indent
    /// keeps the words.
    // shortcut: the app gives the document after all the ops of one update, thus a redo of Enter and of
    // typing counts the Enter as a change, and Enter at the start of a line moves its words and counts too;
    // give each op its own document if a mark of the same words goes too early for users.
    pub fn changes_text(&self, document: &Document) -> bool {
        let text_of = |id: &BlockId| {
            document
                .index_of(*id)
                .map(|at| document.blocks()[at].text())
        };
        match self {
            Self::InsertText { .. } | Self::DeleteText { .. } | Self::RemoveBlocks { .. } => true,
            Self::SplitBlock { new, .. } => text_of(new).is_some_and(|text| !text.is_empty()),
            Self::JoinBlocks { block, at, .. } => {
                text_of(block).is_some_and(|text| text.len() > *at)
            }
            Self::SetKinds { .. }
            | Self::SetStyles { .. }
            | Self::Indent { .. }
            | Self::MoveBlocks { .. }
            | Self::InsertBlocks { .. }
            | Self::InsertColumn { .. }
            | Self::RemoveColumn { .. }
            | Self::MoveColumn { .. }
            | Self::ReorderChildren { .. } => false,
        }
    }

    /// Gives `save` each block whose row a save must write after this op. `document` is the
    /// document after the op, and `index` is the index that `Document::apply` returned. A change of
    /// styles or of kinds gives only the blocks with new styles or kinds, such as the two ends of a
    /// colour pick after ⌘A, or the cells of a fill. A change of a column gives only its cells, a
    /// moved column gives only the cells that moved to its new place, and a new order of the
    /// children gives only the children that moved. A block can come more than once.
    pub fn changed_blocks(&self, document: &Document, index: usize, mut save: impl FnMut(BlockId)) {
        if let Self::InsertColumn { cells, .. } | Self::RemoveColumn { cells, .. } = self {
            return cells.iter().for_each(|cell| save(cell.id()));
        }
        // The other cells keep their order, thus a save of the moved cells after the cell before
        // each of them gives the database the new order.
        if let Self::MoveColumn { to, .. } = self {
            return document
                .cells_at_column(index, *to)
                .for_each(|cell| save(cell.id()));
        }
        if let Self::ReorderChildren { order, .. } = self {
            return document
                .reordered_blocks(index, order)
                .for_each(|block| save(block.id()));
        }
        save(self.block());
        // The number of whole blocks from `index` that the op changed.
        let count = match self {
            Self::SplitBlock { new, .. } => return save(*new),
            Self::JoinBlocks { second, .. } => return save(*second),
            Self::SetStyles { from, to, .. } => {
                let blocks = &document.blocks()[index..index + to.len()];
                let changed = blocks.iter().zip(from.iter().zip(to.iter()));
                for (block, _) in changed.filter(|(_, (old, new))| old != new) {
                    save(block.id());
                }
                return;
            }
            Self::SetKinds { from, to, .. } => {
                let blocks = &document.blocks()[index..index + to.len()];
                let changed = blocks.iter().zip(from.iter().zip(to.iter()));
                for (block, _) in changed.filter(|(_, (old, new))| old != new) {
                    save(block.id());
                }
                return;
            }
            Self::InsertBlocks { blocks, .. } | Self::RemoveBlocks { blocks, .. } => {
                return blocks.iter().for_each(|block| save(block.id()));
            }
            Self::InsertText { .. }
            | Self::DeleteText { .. }
            | Self::InsertColumn { .. }
            | Self::RemoveColumn { .. }
            | Self::MoveColumn { .. }
            | Self::ReorderChildren { .. } => return,
            Self::Indent { count, .. } | Self::MoveBlocks { count, .. } => *count,
        };
        for block in &document.blocks()[index..index + count] {
            save(block.id());
        }
    }

    /// The op that undoes this op. A delete keeps its text, a join keeps its offset and the
    /// kind of the block that goes, and a change of kinds keeps the old kinds, thus each op
    /// has an exact inverse.
    pub fn inverse(&self) -> Self {
        match self.clone() {
            Self::InsertText {
                block,
                at,
                text,
                spans,
            } => Self::DeleteText {
                block,
                at,
                text,
                spans,
            },
            Self::DeleteText {
                block,
                at,
                text,
                spans,
            } => Self::InsertText {
                block,
                at,
                text,
                spans,
            },
            Self::SplitBlock {
                block,
                at,
                new,
                kind,
                depth,
            } => Self::JoinBlocks {
                block,
                at,
                second: new,
                kind,
                depth,
            },
            Self::JoinBlocks {
                block,
                at,
                second,
                kind,
                depth,
            } => Self::SplitBlock {
                block,
                at,
                new: second,
                kind,
                depth,
            },
            Self::SetKinds { block, from, to } => Self::SetKinds {
                block,
                from: to,
                to: from,
            },
            Self::SetStyles { block, from, to } => Self::SetStyles {
                block,
                from: to,
                to: from,
            },
            Self::Indent { block, count, by } => Self::Indent {
                block,
                count,
                by: -by,
            },
            Self::InsertBlocks { after, blocks } => Self::RemoveBlocks { after, blocks },
            Self::RemoveBlocks { after, blocks } => Self::InsertBlocks { after, blocks },
            Self::ReorderChildren { parent, order } => {
                let mut opposite = vec![0; order.len()];
                for (new, &old) in order.iter().enumerate() {
                    opposite[old] = new;
                }
                Self::ReorderChildren {
                    parent,
                    order: opposite,
                }
            }
            Self::InsertColumn { table, at, cells } => Self::RemoveColumn { table, at, cells },
            Self::RemoveColumn { table, at, cells } => Self::InsertColumn { table, at, cells },
            Self::MoveColumn { table, from, to } => Self::MoveColumn {
                table,
                from: to,
                to: from,
            },
            Self::MoveBlocks {
                block,
                count,
                from,
                after,
                by,
            } => Self::MoveBlocks {
                block,
                count,
                from: after,
                after: from,
                by: -by,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Block, Document};

    /// Whether `op` changes the words of the document with the lines `texts`, after it applies.
    fn changes(texts: &[&str], op: impl Fn(&[BlockId]) -> Op) -> bool {
        let blocks: Vec<Block> = texts
            .iter()
            .map(|text| Block::new(BlockId::new(), (*text).to_owned()))
            .collect();
        let ids: Vec<BlockId> = blocks.iter().map(Block::id).collect();
        let mut document = Document::new(blocks);
        let op = op(&ids);
        document.apply(&op);
        op.changes_text(&document)
    }

    /// Only a split or a join that moves words changes the text. Enter at the start of a line moves all its
    /// words to the new line, thus it counts.
    #[test]
    fn a_split_or_a_join_changes_the_text_only_when_words_move() {
        let split = |at| {
            move |ids: &[BlockId]| Op::SplitBlock {
                block: ids[0],
                at,
                new: BlockId::new(),
                kind: BlockKind::Paragraph,
                depth: 0,
            }
        };
        assert!(!changes(&["the cat"], split(7)));
        assert!(changes(&["the cat"], split(3)));
        assert!(changes(&["the cat"], split(0)));
        let join = |ids: &[BlockId]| Op::JoinBlocks {
            block: ids[0],
            at: 7,
            second: ids[1],
            kind: BlockKind::Paragraph,
            depth: 0,
        };
        assert!(!changes(&["the cat", ""], join));
        assert!(changes(&["the cat", " sat"], join));
        let kind = |ids: &[BlockId]| Op::SetKinds {
            block: ids[0],
            from: vec![BlockKind::Paragraph],
            to: vec![BlockKind::Heading1],
        };
        assert!(!changes(&["the cat"], kind));
    }
}
