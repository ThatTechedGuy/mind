//! The index from the key of each block of an open page to the position of the block.

use std::collections::HashMap;

use crate::contract::blocks::{Block, BlockKey};
use crate::contract::operations::BlockPosition;
use crate::contract::pages::Page;

const INDEX_HAS_EACH_BLOCK: &str = "the index has each block of the page";

/// The parent block of each block of a page, and the index of the block in its list.
///
/// A change to a list of blocks moves the blocks after the change. The index does not
/// correct their stored indexes, because that work is too slow for one key on a long page.
/// Thus a stored index can be old. A search corrects it. The search starts at the stored
/// index, because the block is usually near it.
#[derive(Debug, Clone, Default)]
pub(super) struct BlockPositions {
    positions: HashMap<BlockKey, BlockPosition>,
}

impl BlockPositions {
    /// Makes the index of a page. Each key must be one time in the page.
    pub(super) fn from_page(page: &Page) -> Self {
        let mut block_positions = Self::default();
        block_positions.add_blocks(BlockPosition::at_top_level(0), page.blocks());
        block_positions
    }

    /// Returns `true` if the page has a block with this key.
    pub(super) fn contains_block(&self, block: BlockKey) -> bool {
        self.positions.contains_key(&block)
    }

    /// Returns the parent block of a block, or `None` for a top-level block.
    pub(super) fn parent_block(&self, block: BlockKey) -> Option<BlockKey> {
        self.positions.get(&block)?.parent_block()
    }

    /// Adds `blocks` and their child blocks. The first block is at `first_position`.
    pub(super) fn add_blocks(&mut self, first_position: BlockPosition, blocks: &[Block]) {
        self.set_positions(first_position, blocks);
        for block in blocks {
            let first_child_position = BlockPosition::in_parent_block(block.key(), 0);
            self.add_blocks(first_child_position, block.child_blocks());
        }
    }

    /// Stores the position of each block of `blocks`. The first block is at `first_position`.
    ///
    /// The child blocks keep their positions, because a position names the parent block.
    pub(super) fn set_positions(&mut self, first_position: BlockPosition, blocks: &[Block]) {
        for (offset, block) in blocks.iter().enumerate() {
            let position = position_in_list(
                first_position.parent_block(),
                first_position.index() + offset,
            );
            self.positions.insert(block.key(), position);
        }
    }

    /// Removes `blocks` and their child blocks.
    pub(super) fn remove_blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.positions.remove(&block.key());
            self.remove_blocks(block.child_blocks());
        }
    }

    /// Returns the index of each ancestor of a block in its list, from the top level down,
    /// and then the index of the block. Returns `None` if the page has no such block.
    ///
    /// The order of two index paths is the order of their blocks in the page.
    pub(super) fn find_index_path(&mut self, page: &Page, block: BlockKey) -> Option<Vec<usize>> {
        let mut keys_from_block = vec![block];
        let mut parent_block = self.positions.get(&block)?.parent_block();
        while let Some(parent) = parent_block {
            keys_from_block.push(parent);
            parent_block = self.parent_block(parent);
        }
        let mut block_list = page.blocks();
        let mut index_path = Vec::with_capacity(keys_from_block.len());
        for key in keys_from_block.into_iter().rev() {
            let index = self.find_index_in_list(block_list, key);
            index_path.push(index);
            block_list = block_list[index].child_blocks();
        }
        Some(index_path)
    }

    /// Returns the position of a block as it is now, or `None` if the page has no such block.
    pub(super) fn find_position(&mut self, page: &Page, block: BlockKey) -> Option<BlockPosition> {
        let index_path = self.find_index_path(page, block)?;
        let index = *index_path
            .last()
            .expect("an index path ends with the index of its block");
        Some(position_in_list(self.parent_block(block), index))
    }

    /// Returns the index of a block in the list that contains it, and corrects the stored index.
    fn find_index_in_list(&mut self, block_list: &[Block], block: BlockKey) -> usize {
        let position = self.positions.get_mut(&block).expect(INDEX_HAS_EACH_BLOCK);
        let is_at = |index: usize| {
            block_list
                .get(index)
                .is_some_and(|candidate| candidate.key() == block)
        };
        let stored_index = position.index().min(block_list.len());
        if is_at(stored_index) {
            return stored_index;
        }
        let index = (1..=block_list.len())
            .find_map(|distance| {
                let before = stored_index.checked_sub(distance);
                let after = stored_index.checked_add(distance);
                before.into_iter().chain(after).find(|&index| is_at(index))
            })
            .expect("the list of the parent block has the block");
        *position = position_in_list(position.parent_block(), index);
        index
    }
}

/// Returns the position `index` in the child blocks of `parent_block`, or in the top level.
pub(super) fn position_in_list(parent_block: Option<BlockKey>, index: usize) -> BlockPosition {
    match parent_block {
        Some(parent) => BlockPosition::in_parent_block(parent, index),
        None => BlockPosition::at_top_level(index),
    }
}
