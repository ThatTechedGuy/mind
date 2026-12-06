//! The random selection of block kinds and the assembly of their Markdown into one sequence.

use crate::block_markdown;
use crate::inline;
use crate::random::RandomSource;
use crate::words;

/// The type of one generated block.
///
/// A list item is one block. Each child block of a toggle is also one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BlockKind {
    Text,
    Heading,
    BulletItem,
    NumberedItem,
    ToDoItem,
    Toggle,
    ToggleHeading,
    Quote,
    Callout,
    Divider,
    Code,
    Image,
    Table,
    /// Markdown with no Mind block: Heading 5–6, HTML, and footnotes.
    Raw,
}

/// The relative frequency of each block kind.
const BLOCK_KIND_WEIGHTS: &[(BlockKind, usize)] = &[
    (BlockKind::Text, 30),
    (BlockKind::Heading, 6),
    (BlockKind::BulletItem, 10),
    (BlockKind::NumberedItem, 6),
    (BlockKind::ToDoItem, 6),
    (BlockKind::Toggle, 5),
    (BlockKind::ToggleHeading, 3),
    (BlockKind::Quote, 4),
    (BlockKind::Callout, 4),
    (BlockKind::Divider, 3),
    (BlockKind::Code, 6),
    (BlockKind::Image, 4),
    (BlockKind::Table, 4),
    (BlockKind::Raw, 9),
];

/// The deepest toggle is in a toggle that is in a toggle.
const MAX_TOGGLE_NESTING: usize = 2;
/// The deepest list item has two parent items.
const MAX_LIST_DEPTH: usize = 2;
/// The page titles and the image files that blocks can refer to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LinkTargets<'a> {
    page_titles: &'a [String],
    image_files: &'a [String],
}

impl<'a> LinkTargets<'a> {
    /// Makes the link targets.
    ///
    /// The `[[...]]` links use `page_titles`. The images use the file names in `image_files`.
    /// If `image_files` is empty, the blocks have no images.
    pub(crate) fn new(page_titles: &'a [String], image_files: &'a [String]) -> Self {
        Self {
            page_titles,
            image_files,
        }
    }

    /// Returns the titles for the `[[...]]` links.
    pub(crate) fn page_titles(&self) -> &'a [String] {
        self.page_titles
    }

    /// Returns the file names in `_assets/` for the images.
    pub(crate) fn image_files(&self) -> &'a [String] {
        self.image_files
    }
}

/// Returns exactly `count` random blocks as Markdown.
///
/// A blank line separates two blocks. The text has no final new line.
pub(crate) fn random_blocks_markdown(
    random: &mut RandomSource,
    count: usize,
    targets: LinkTargets<'_>,
) -> String {
    let mut blocks = GeneratedBlocks::new(random, targets, 0);
    blocks.add_random_blocks_until(count);
    blocks.block_texts.join("\n\n")
}

/// The Markdown text and the kinds of the blocks that the generator added.
struct GeneratedBlocks<'r, 't> {
    random: &'r mut RandomSource,
    targets: LinkTargets<'t>,
    /// The number of toggles around these blocks.
    toggle_nesting: usize,
    /// The text of one list or one toggle is one item, with its child blocks.
    block_texts: Vec<String>,
    block_kinds: Vec<BlockKind>,
}

impl<'r, 't> GeneratedBlocks<'r, 't> {
    fn new(random: &'r mut RandomSource, targets: LinkTargets<'t>, toggle_nesting: usize) -> Self {
        Self {
            random,
            targets,
            toggle_nesting,
            block_texts: Vec::new(),
            block_kinds: Vec::new(),
        }
    }

    /// Adds random blocks until the block count is exactly `count`.
    fn add_random_blocks_until(&mut self, count: usize) {
        while self.block_kinds.len() < count {
            self.add_random_block(count - self.block_kinds.len());
        }
    }

    /// Adds one block, or one list or toggle with a maximum of `blocks_left` blocks.
    fn add_random_block(&mut self, blocks_left: usize) {
        let kind = self.random_fitting_kind(blocks_left);
        let random = &mut *self.random;
        let targets = self.targets;
        let text = match kind {
            BlockKind::Text => block_markdown::random_paragraph(random, targets),
            BlockKind::Heading => block_markdown::random_heading(random),
            BlockKind::Quote => block_markdown::random_quote(random, targets),
            BlockKind::Callout => block_markdown::random_callout(random, targets),
            BlockKind::Divider => String::from("---"),
            BlockKind::Code => block_markdown::random_code_block(random),
            BlockKind::Image => block_markdown::random_image(random, targets),
            BlockKind::Table => block_markdown::random_table(random),
            BlockKind::Raw if blocks_left >= 2 && random.succeeds_in_percent(25) => {
                return self.add_random_footnote();
            }
            BlockKind::Raw => block_markdown::random_raw_block(random),
            BlockKind::BulletItem | BlockKind::NumberedItem | BlockKind::ToDoItem => {
                return self.add_random_list(kind, blocks_left);
            }
            BlockKind::Toggle | BlockKind::ToggleHeading => {
                return self.add_random_toggle(kind, blocks_left);
            }
        };
        self.push_block(text, &[kind]);
    }

    /// Returns a random kind that fits at this position.
    ///
    /// If the random kind does not fit, the function returns `Text`.
    fn random_fitting_kind(&mut self, blocks_left: usize) -> BlockKind {
        let kind = self.random.pick_one_by_weight(BLOCK_KIND_WEIGHTS);
        let fits = match kind {
            BlockKind::Toggle | BlockKind::ToggleHeading => {
                blocks_left >= 2 && self.toggle_nesting < MAX_TOGGLE_NESTING
            }
            // A divider on the first line of a file starts the YAML properties.
            BlockKind::Divider => !self.block_texts.is_empty(),
            BlockKind::Image => !self.targets.image_files.is_empty(),
            _ => true,
        };
        if fits { kind } else { BlockKind::Text }
    }

    /// Adds one Markdown text and the kinds of all blocks in it.
    fn push_block(&mut self, text: String, kinds: &[BlockKind]) {
        self.block_texts.push(text);
        self.block_kinds.extend_from_slice(kinds);
    }

    /// Adds a list of 1–6 items of one kind, with some nested items.
    fn add_random_list(&mut self, kind: BlockKind, blocks_left: usize) {
        let count = self.random.number_in(1..=blocks_left.min(6));
        let mut numbers = [0; MAX_LIST_DEPTH + 1];
        let mut depth = 0;
        let mut lines = Vec::with_capacity(count);
        for index in 0..count {
            if index > 0 {
                depth = self.random.number_in(0..=(depth + 1).min(MAX_LIST_DEPTH));
            }
            numbers[depth] += 1;
            numbers[depth + 1..].fill(0);
            lines.push(block_markdown::random_list_item(
                self.random,
                self.targets,
                kind,
                depth,
                numbers[depth],
            ));
        }
        self.push_block(lines.join("\n"), &vec![kind; count]);
    }

    /// Adds a toggle or a toggle heading with 1–4 child blocks in its callout body.
    fn add_random_toggle(&mut self, kind: BlockKind, blocks_left: usize) {
        let first_line = block_markdown::random_toggle_first_line(self.random, kind);
        let child_count = self.random.number_in(1..=(blocks_left - 1).min(4));

        let mut children = GeneratedBlocks::new(self.random, self.targets, self.toggle_nesting + 1);
        children.add_random_blocks_until(child_count);
        let mut lines = vec![first_line];
        let children_markdown = children.block_texts.join("\n\n");
        lines.extend(
            children_markdown
                .lines()
                .map(block_markdown::add_quote_marker),
        );
        let mut kinds = vec![kind];
        kinds.append(&mut children.block_kinds);
        self.push_block(lines.join("\n"), &kinds);
    }

    /// Adds a paragraph with a footnote reference, then the footnote.
    ///
    /// The footnote is a raw block, because Mind has no footnote block.
    fn add_random_footnote(&mut self) {
        let label = words::random_block_id(self.random);
        let line = inline::random_marked_line(self.random, self.targets.page_titles());
        let note = words::random_words(self.random, 2..=10);
        self.push_block(format!("{line}[^{label}]"), &[BlockKind::Text]);
        self.push_block(format!("[^{label}]: {note}"), &[BlockKind::Raw]);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::random::Seed;

    fn random_block_kinds(count: usize, seed: u64) -> Vec<BlockKind> {
        let mut random = RandomSource::new(Seed::new(seed));
        let page_titles = vec![String::from("Linked page")];
        let image_files = vec![String::from("0123456789abcdef.png")];
        let targets = LinkTargets::new(&page_titles, &image_files);
        let mut blocks = GeneratedBlocks::new(&mut random, targets, 0);
        blocks.add_random_blocks_until(count);
        blocks.block_kinds
    }

    #[test]
    fn makes_the_exact_block_count() {
        for count in [1, 2, 3, 10, 257, 10_000] {
            assert_eq!(random_block_kinds(count, 9).len(), count);
        }
    }

    #[test]
    fn long_page_has_each_block_kind() {
        let seen: HashSet<BlockKind> = random_block_kinds(10_000, 1).into_iter().collect();
        assert_eq!(seen.len(), BLOCK_KIND_WEIGHTS.len(), "{seen:?}");
    }
}
