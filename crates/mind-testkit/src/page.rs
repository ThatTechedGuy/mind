//! The long page of mixed blocks, for the speed tests of the editor and of the operations.

use crate::block_sequence::{self, LinkTargets};
use crate::random::{RandomSource, Seed};
use crate::words;

/// The number of blocks on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockCount(usize);

impl BlockCount {
    /// The page of the speed pass rule in tech plan section 5 has 10,000 blocks.
    pub const SPEED_TEST: Self = Self(10_000);

    /// Makes a block count.
    pub const fn new(blocks: usize) -> Self {
        Self(blocks)
    }

    /// Returns the number of blocks.
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Returns the Markdown of a page with YAML properties and exactly `blocks` mixed blocks.
///
/// The page has each block type of PRD E1 and some nested lists and toggles.
/// It also has raw blocks, block IDs (`^id`), `[[...]]` links, and each inline mark of PRD E5.
/// A list item is one block. Each child block of a toggle is also one block.
/// The images refer to files in `_assets/` that do not exist.
pub fn random_mixed_page_markdown(blocks: BlockCount, seed: Seed) -> String {
    let mut random = RandomSource::new(seed);
    let page_titles: Vec<String> = (0..64).map(|_| words::random_title(&mut random)).collect();
    let image_files: Vec<String> = (0..16)
        .map(|_| format!("{:016x}.png", random.next_u64()))
        .collect();
    let properties = random_long_page_properties_yaml(&mut random);
    let targets = LinkTargets::new(&page_titles, &image_files);
    let body = block_sequence::random_blocks_markdown(&mut random, blocks.get(), targets);
    format!("{properties}\n{body}\n")
}

/// Returns the YAML properties of the long page between two `---` lines.
///
/// The properties are always one tag and a `created` date.
fn random_long_page_properties_yaml(random: &mut RandomSource) -> String {
    let tag = words::random_word(random);
    let created = words::random_date(random);
    format!("---\ntags:\n  - {tag}\ncreated: {created}\n---\n")
}
