//! The rows of the virtual list: the blocks of a page as one flat list in page order.

use std::collections::HashMap;

use mind_core::contract::blocks::{Block, BlockKey};
use mind_core::contract::operations::PageChange;
use mind_core::contract::pages::Page;

/// One row: one block at one depth of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlockRow {
    key: BlockKey,
    /// The number of parent blocks above the block. A top-level block has the depth 0.
    depth: usize,
    /// The row of the parent block, or `None` for a top-level block.
    parent_row: Option<usize>,
    /// The number of blocks before the block in the list that contains it.
    index_in_parent_block: usize,
}

/// The rows that changed after a list of page changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ChangedRows {
    /// Only the content of these rows changed. Each row keeps its index, its key, and its depth.
    ///
    /// The row indexes are in ascending order, and each index is in the list one time.
    ContentOfRows(Vec<usize>),
    /// The list has different rows now. Read each row again.
    AllRows {
        /// The number of rows after the change.
        row_count: usize,
    },
}

/// The blocks of a page as one flat list: one row for each block at each depth.
///
/// A parent block is the row before its first child block (depth first). The rows hold keys
/// and positions only. The page holds the blocks.
///
/// The rows also contain the child blocks of a closed toggle. Task 2.1 hides them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BlockRows {
    rows: Vec<BlockRow>,
    row_of_key: HashMap<BlockKey, usize>,
}

impl BlockRows {
    /// Makes the rows of a page. The function examines each block one time.
    pub fn from_page(page: &Page) -> Self {
        let mut block_rows = Self::default();
        block_rows.append_rows_of_blocks(page.blocks(), 0, None);
        block_rows
    }

    /// Adds the rows of `blocks` and of their child blocks to the end of the list.
    fn append_rows_of_blocks(&mut self, blocks: &[Block], depth: usize, parent_row: Option<usize>) {
        for (index_in_parent_block, block) in blocks.iter().enumerate() {
            let row = self.rows.len();
            self.rows.push(BlockRow {
                key: block.key(),
                depth,
                parent_row,
                index_in_parent_block,
            });
            self.row_of_key.insert(block.key(), row);
            self.append_rows_of_blocks(block.child_blocks(), depth + 1, Some(row));
        }
    }

    /// Returns the number of rows, which is the number of blocks at all depths.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns the key of the block of a row, or `None` for a row after the last row.
    pub fn key_of_row(&self, row: usize) -> Option<BlockKey> {
        self.rows.get(row).map(|block_row| block_row.key)
    }

    /// Returns the number of parent blocks above the block of a row. A top-level block gives 0.
    ///
    /// Returns `None` for a row after the last row.
    pub fn depth_of_row(&self, row: usize) -> Option<usize> {
        self.rows.get(row).map(|block_row| block_row.depth)
    }

    /// Returns the row of the block with this key, or `None` if the rows do not have the key.
    ///
    /// The function does not examine the rows. It is safe on the path of a key event.
    pub fn row_of_key(&self, key: BlockKey) -> Option<usize> {
        self.row_of_key.get(&key).copied()
    }

    /// Returns the block of a row from the page that the rows describe.
    ///
    /// The function examines only the parent blocks of the block, not each block of the page.
    ///
    /// Returns `None` for a row after the last row, and when `page` does not have the block at
    /// the position that the rows give. Then the rows are not the rows of `page`.
    pub fn block_of_row<'page>(&self, page: &'page Page, row: usize) -> Option<&'page Block> {
        let block_row = self.rows.get(row)?;
        let sibling_blocks = match block_row.parent_row {
            None => page.blocks(),
            Some(parent_row) => self.block_of_row(page, parent_row)?.child_blocks(),
        };
        sibling_blocks
            .get(block_row.index_in_parent_block)
            .filter(|block| block.key() == block_row.key)
    }

    /// Returns the block with this key from the page that the rows describe.
    ///
    /// The function does not use [`Page::find_block`]. It is safe on the path of a key event.
    /// Returns `None` in each case where [`BlockRows::block_of_row`] returns `None`.
    pub fn block_of_key<'page>(&self, page: &'page Page, key: BlockKey) -> Option<&'page Block> {
        self.block_of_row(page, self.row_of_key(key)?)
    }

    /// Updates the rows after changes to the page, and returns the rows that changed.
    ///
    /// `page` is the page after the changes. A change of content or of properties needs no
    /// work. A change of structure makes all rows again, which examines each block one time.
    /// Task 2.1 can replace only the rows of the changed blocks.
    pub fn apply_page_changes(&mut self, page: &Page, changes: &[PageChange]) -> ChangedRows {
        if changes.iter().copied().any(changes_page_structure) {
            *self = Self::from_page(page);
        }
        self.find_changed_rows(changes)
    }

    /// Returns the rows that a list of page changes changed.
    ///
    /// Call this function after [`BlockRows::apply_page_changes`] got the same changes.
    /// A content change of a block that the rows do not have gives no row.
    pub fn find_changed_rows(&self, changes: &[PageChange]) -> ChangedRows {
        if changes.iter().copied().any(changes_page_structure) {
            return ChangedRows::AllRows {
                row_count: self.row_count(),
            };
        }
        let mut rows_with_changed_content: Vec<usize> = changes
            .iter()
            .filter_map(|change| match change {
                PageChange::BlockContentChanged(key) => self.row_of_key(*key),
                _ => None,
            })
            .collect();
        rows_with_changed_content.sort_unstable();
        rows_with_changed_content.dedup();
        ChangedRows::ContentOfRows(rows_with_changed_content)
    }
}

/// Returns `true` if a change gives the page a different list of blocks or a different order.
fn changes_page_structure(change: PageChange) -> bool {
    match change {
        PageChange::BlockInserted(_)
        | PageChange::BlockRemoved(_)
        | PageChange::BlockMoved(_)
        | PageChange::PageReplaced => true,
        PageChange::BlockContentChanged(_) | PageChange::PropertiesChanged => false,
    }
}

#[cfg(test)]
mod tests {
    use mind_core::contract::blocks::BlockContent;
    use mind_core::contract::inlines::InlineText;

    use super::*;

    fn key(number: u64) -> BlockKey {
        BlockKey::from_number(number)
    }

    fn text_block(number: u64) -> Block {
        Block::new(
            key(number),
            BlockContent::Text(InlineText::from_plain_text("text")),
        )
    }

    fn list_item(number: u64, child_blocks: Vec<Block>) -> Block {
        Block::new(
            key(number),
            BlockContent::BulletedListItem(InlineText::from_plain_text("item")),
        )
        .with_child_blocks(child_blocks)
    }

    /// The page, with the depth of each block:
    ///
    /// ```text
    /// 10            depth 0, row 0
    /// 20            depth 0, row 1
    ///   21          depth 1, row 2
    ///     22        depth 2, row 3
    ///   23          depth 1, row 4
    /// 30            depth 0, row 5
    /// ```
    fn nested_page() -> Page {
        let deepest = text_block(22);
        let first_child = list_item(21, vec![deepest]);
        let second_child = text_block(23);
        let parent = list_item(20, vec![first_child, second_child]);
        Page::new(None, vec![text_block(10), parent, text_block(30)])
    }

    #[test]
    fn rows_are_in_page_order_with_the_depth_of_each_block() {
        let rows = BlockRows::from_page(&nested_page());
        assert_eq!(rows.row_count(), 6);
        let expected = [(10, 0), (20, 0), (21, 1), (22, 2), (23, 1), (30, 0)];
        for (row, (number, depth)) in expected.into_iter().enumerate() {
            assert_eq!(rows.key_of_row(row), Some(key(number)));
            assert_eq!(rows.depth_of_row(row), Some(depth));
            assert_eq!(rows.row_of_key(key(number)), Some(row));
        }
    }

    #[test]
    fn row_after_the_last_row_and_unknown_key_give_none() {
        let page = nested_page();
        let rows = BlockRows::from_page(&page);
        assert_eq!(rows.key_of_row(6), None);
        assert_eq!(rows.depth_of_row(6), None);
        assert_eq!(rows.block_of_row(&page, 6), None);
        assert_eq!(rows.row_of_key(key(99)), None);
        assert_eq!(rows.block_of_key(&page, key(99)), None);
    }

    #[test]
    fn block_of_row_gives_the_same_block_as_find_block_at_each_depth() {
        let page = nested_page();
        let rows = BlockRows::from_page(&page);
        for row in 0..rows.row_count() {
            let block = rows.block_of_row(&page, row).unwrap();
            assert_eq!(Some(block.key()), rows.key_of_row(row));
            assert!(std::ptr::eq(block, page.find_block(block.key()).unwrap()));
            assert!(std::ptr::eq(
                block,
                rows.block_of_key(&page, block.key()).unwrap()
            ));
        }
        assert_eq!(rows.block_of_row(&page, 3).unwrap().key(), key(22));
        assert_eq!(rows.block_of_row(&page, 4).unwrap().key(), key(23));
    }

    #[test]
    fn block_of_row_gives_none_for_a_page_that_the_rows_do_not_describe() {
        let rows = BlockRows::from_page(&nested_page());
        let different_page = Page::new(None, vec![text_block(10), text_block(77)]);
        assert_eq!(
            rows.block_of_row(&different_page, 0).unwrap().key(),
            key(10)
        );
        // Row 1 is the block 20, but this page has the block 77 there.
        assert_eq!(rows.block_of_row(&different_page, 1), None);
        // Row 3 is below the block 20, which this page does not have.
        assert_eq!(rows.block_of_row(&different_page, 3), None);
        assert_eq!(rows.block_of_row(&Page::default(), 0), None);
    }

    #[test]
    fn empty_page_has_no_rows() {
        let rows = BlockRows::from_page(&Page::default());
        assert_eq!(rows.row_count(), 0);
        assert_eq!(rows.key_of_row(0), None);
        assert_eq!(rows, BlockRows::default());
    }

    #[test]
    fn content_changes_give_their_rows_in_ascending_order_one_time() {
        let page = nested_page();
        let mut rows = BlockRows::from_page(&page);
        let rows_before = rows.clone();
        let changes = [
            PageChange::BlockContentChanged(key(23)),
            PageChange::PropertiesChanged,
            PageChange::BlockContentChanged(key(10)),
            PageChange::BlockContentChanged(key(23)),
            PageChange::BlockContentChanged(key(99)),
        ];
        let changed_rows = rows.apply_page_changes(&page, &changes);
        assert_eq!(changed_rows, ChangedRows::ContentOfRows(vec![0, 4]));
        assert_eq!(rows, rows_before);
    }

    #[test]
    fn no_changes_and_a_properties_change_give_no_rows() {
        let page = nested_page();
        let mut rows = BlockRows::from_page(&page);
        assert_eq!(
            rows.apply_page_changes(&page, &[]),
            ChangedRows::ContentOfRows(Vec::new())
        );
        assert_eq!(
            rows.apply_page_changes(&page, &[PageChange::PropertiesChanged]),
            ChangedRows::ContentOfRows(Vec::new())
        );
    }

    #[test]
    fn each_structure_change_makes_all_rows_again() {
        let structure_changes = [
            PageChange::BlockInserted(key(40)),
            PageChange::BlockRemoved(key(21)),
            PageChange::BlockMoved(key(40)),
            PageChange::PageReplaced,
        ];
        // The page after the change: the block 21 with its child block is not there, and the
        // block 40 is the first child block of the block 20.
        let parent = list_item(20, vec![text_block(40), text_block(23)]);
        let page_after = Page::new(None, vec![text_block(10), parent, text_block(30)]);
        for structure_change in structure_changes {
            let mut rows = BlockRows::from_page(&nested_page());
            let changes = [PageChange::BlockContentChanged(key(10)), structure_change];
            let changed_rows = rows.apply_page_changes(&page_after, &changes);
            assert_eq!(changed_rows, ChangedRows::AllRows { row_count: 5 });
            assert_eq!(rows, BlockRows::from_page(&page_after));
            assert_eq!(rows.row_of_key(key(21)), None);
            assert_eq!(rows.row_of_key(key(22)), None);
            assert_eq!(rows.row_of_key(key(40)), Some(2));
            assert_eq!(rows.depth_of_row(2), Some(1));
            assert_eq!(rows.row_of_key(key(30)), Some(4));
            assert_eq!(rows.find_changed_rows(&changes), changed_rows);
        }
    }
}
