//! What: This file is responsible for the order of the children of a block in a document. It puts
//! the children in a new order, finds the blocks that this moved, and finds where a block goes.
//! Why: a sort of a table changes the order of its rows (step 5.4 of Slice 5). A table of 1,000
//! rows must sort in less than one frame, thus the page changes in one pass, not in one move for
//! each row.
//! How: the children of the block leave the page in one drain, and come back in one splice in
//! the new order. A child is a block with all its blocks that are deeper. `order` says which old
//! child is at each new place. A view of the note that did not make the change asks
//! `index_after_reorder` for the new index of its caret.

use super::Document;
use crate::Block;

impl Document {
    /// The index of the first block of each child of block `parent`, and then the end of the
    /// last child. A block with no children gives only its end.
    fn child_starts(&self, parent: usize) -> Vec<usize> {
        let end = self.children_end(parent);
        let mut starts = Vec::new();
        let mut at = parent + 1;
        while at < end {
            starts.push(at);
            at = self.children_end(at);
        }
        starts.push(end);
        starts
    }

    /// Puts the children of block `parent` in a new order: the child at place `new` is the old
    /// child `order[new]`. A child keeps its blocks, thus no block is cloned.
    pub(super) fn reorder_children(&mut self, parent: usize, order: &[usize]) {
        let starts = self.child_starts(parent);
        debug_assert_eq!(order.len() + 1, starts.len(), "the op names each child");
        let first = starts[0];
        let mut old: Vec<Option<Block>> = self
            .blocks
            .drain(first..starts[order.len()])
            .map(Some)
            .collect();
        let mut new = Vec::with_capacity(old.len());
        for &child in order {
            let range = starts[child] - first..starts[child + 1] - first;
            let blocks = old[range].iter_mut();
            new.extend(blocks.map(|block| block.take().expect("the order has each child once")));
        }
        self.blocks.splice(first..first, new);
    }

    /// The blocks that `Op::ReorderChildren` moved in block `parent`: all the blocks of each
    /// child that is not at its old place. `self` is the document after the op. A save of these
    /// blocks leaves the children that did not move as they are.
    pub fn reordered_blocks<'a>(
        &'a self,
        parent: usize,
        order: &'a [usize],
    ) -> impl Iterator<Item = &'a Block> {
        let starts = self.child_starts(parent);
        let moved = order.iter().enumerate().filter(|&(new, &old)| new != old);
        moved.flat_map(move |(new, _)| &self.blocks[starts[new]..starts[new + 1]])
    }

    /// The index of block `old` after `Op::ReorderChildren` put the children of block `parent`
    /// in `order`. `self` is the document after the op. A block that is not a child of the
    /// parent, or a block in it, keeps its index.
    pub fn index_after_reorder(&self, parent: usize, order: &[usize], old: usize) -> usize {
        let starts = self.child_starts(parent);
        if old <= parent || old >= starts[order.len()] {
            return old;
        }
        // The size of each old child, which is the size of the child that has it now.
        let mut sizes = vec![0; order.len()];
        for (new, &child) in order.iter().enumerate() {
            sizes[child] = starts[new + 1] - starts[new];
        }
        let mut at = starts[0];
        let old_starts: Vec<usize> = sizes
            .iter()
            .map(|size| {
                at += size;
                at - size
            })
            .collect();
        // `old` is at or after the first child, thus the search finds a child.
        let child = old_starts.partition_point(|&start| start <= old) - 1;
        let new = order
            .iter()
            .position(|&found| found == child)
            .expect("the order has each child once");
        starts[new] + old - old_starts[child]
    }
}
