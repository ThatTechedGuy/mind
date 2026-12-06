//! One page in memory: its properties as YAML text, and its blocks.

use crate::contract::blocks::{Block, BlockKey};

/// The content of one page file.
///
/// The title is not in the page. The name of the page file gives it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Page {
    properties_yaml: Option<String>,
    blocks: Vec<Block>,
}

impl Page {
    /// Makes a page.
    ///
    /// `properties_yaml` is the text between the two `---` lines at the top of the page file.
    /// It is `None` for a file with no such lines.
    pub fn new(properties_yaml: Option<String>, blocks: Vec<Block>) -> Self {
        Self {
            properties_yaml,
            blocks,
        }
    }

    /// Returns the YAML text of the page properties, if the page has properties.
    ///
    /// The page properties module reads and changes this text.
    pub fn properties_yaml(&self) -> Option<&str> {
        self.properties_yaml.as_deref()
    }

    /// Puts a new YAML text in the place of the page properties. `None` removes them.
    pub fn set_properties_yaml(&mut self, properties_yaml: Option<String>) {
        self.properties_yaml = properties_yaml;
    }

    /// Returns the top-level blocks, in the order of the page.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Returns the top-level blocks for a change.
    pub fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    /// Returns the block with this key, at each depth of the page.
    ///
    /// The function examines each block until it finds the key.
    /// On the path of a key event, use an index from keys to blocks.
    pub fn find_block(&self, key: BlockKey) -> Option<&Block> {
        find_block_in(&self.blocks, key)
    }
}

/// Returns the block with this key among `blocks` and their child blocks.
fn find_block_in(blocks: &[Block], key: BlockKey) -> Option<&Block> {
    for block in blocks {
        if block.key() == key {
            return Some(block);
        }
        if let Some(found) = find_block_in(block.child_blocks(), key) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::blocks::{BlockContent, BlockKeySource};
    use crate::contract::inlines::InlineText;

    fn text_block(block_keys: &BlockKeySource, text: &str) -> Block {
        Block::new(
            block_keys.make_block_key(),
            BlockContent::Text(InlineText::from_plain_text(text)),
        )
    }

    #[test]
    fn find_block_looks_in_child_blocks_at_each_depth() {
        let block_keys = BlockKeySource::new();
        let deepest = text_block(&block_keys, "Deepest");
        let middle = Block::new(
            block_keys.make_block_key(),
            BlockContent::BulletedListItem(InlineText::from_plain_text("Middle")),
        )
        .with_child_blocks(vec![deepest.clone()]);
        let top = Block::new(
            block_keys.make_block_key(),
            BlockContent::Quote(InlineText::from_plain_text("Top")),
        )
        .with_child_blocks(vec![middle.clone()]);
        let last = text_block(&block_keys, "Last");
        let page = Page::new(None, vec![top.clone(), last.clone()]);

        assert_eq!(page.find_block(top.key()), Some(&top));
        assert_eq!(page.find_block(middle.key()), Some(&middle));
        assert_eq!(page.find_block(deepest.key()), Some(&deepest));
        assert_eq!(page.find_block(last.key()), Some(&last));
        assert_eq!(page.find_block(block_keys.make_block_key()), None);
    }

    #[test]
    fn page_keeps_the_yaml_text_of_its_properties() {
        let mut page = Page::new(Some(String::from("Status: Done\n")), Vec::new());
        assert_eq!(page.properties_yaml(), Some("Status: Done\n"));
        page.set_properties_yaml(None);
        assert_eq!(page.properties_yaml(), None);
        assert_eq!(page, Page::default());
    }

    #[test]
    fn blocks_mut_changes_the_top_level_blocks() {
        let block_keys = BlockKeySource::new();
        let mut page = Page::default();
        page.blocks_mut().push(text_block(&block_keys, "First"));
        assert_eq!(page.blocks().len(), 1);
    }
}
