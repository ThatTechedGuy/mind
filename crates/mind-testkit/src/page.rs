//! The long page of mixed blocks, for the speed tests of the editor and the operations.

use crate::blocks::{self, Names};
use crate::random::{Random, Seed};
use crate::words;

/// The number of blocks on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockCount(usize);

impl BlockCount {
    /// 10,000 blocks: the page of the speed pass rule (tech plan section 5).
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
/// The page has each block type of PRD E1: text, Heading 1–4, bulleted, numbered, and to-do
/// lists (some nested), toggles, toggle headings, quotes, callouts, dividers, code, images, and
/// tables. It also has raw blocks (Heading 5–6, HTML, and footnotes), block IDs (`^id`),
/// `[[...]]` links, and each inline mark of PRD E5. A list item and each child block of a toggle
/// count as one block. The images refer to files in `_assets/` that do not exist.
pub fn mixed_page(blocks: BlockCount, seed: Seed) -> String {
    let mut random = Random::new(seed);
    let pages: Vec<String> = (0..64).map(|_| words::title(&mut random)).collect();
    let images: Vec<String> = (0..16)
        .map(|_| format!("{:016x}.png", random.next_u64()))
        .collect();
    let properties = properties(&mut random);
    let body = blocks::markdown(&mut random, blocks.get(), Names::new(&pages, &images));
    format!("{properties}\n{body}\n")
}

/// Returns the YAML properties, with the lines `---` around them.
fn properties(random: &mut Random) -> String {
    let tag = words::word(random);
    let created = words::date(random);
    format!("---\ntags:\n  - {tag}\ncreated: {created}\n---\n")
}
