//! The round-trip fuzzer of the Markdown module: an open and a save must not change a page file.

use std::ops::Range;

use mind_core::contract::blocks::{Block, BlockContent, BlockKeySource};
use mind_core::contract::inlines::InlineText;
use mind_core::contract::operations::PageChange;
use mind_core::contract::page_markdown::{PageTextParser, PageTextWriter, ParsedPage};
use mind_core::contract::page_sources::PageSource;
use mind_core::contract::pages::Page;
use mind_core::markdown::PageMarkdownFormat;
use mind_testkit::Seed;
use mind_testkit::fuzz::random_fuzz_file_markdown;
use proptest::prelude::*;

/// A block without its key: the value that two reads of equal Markdown must agree on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BlockShape {
    content: BlockContent,
    block_id: Option<String>,
    child_blocks: Vec<BlockShape>,
}

fn shape_of_blocks(blocks: &[Block]) -> Vec<BlockShape> {
    blocks
        .iter()
        .map(|block| BlockShape {
            content: block.content().clone(),
            block_id: block.block_id().map(|id| id.as_str().to_owned()),
            child_blocks: shape_of_blocks(block.child_blocks()),
        })
        .collect()
}

fn shape_of_page(page: &Page) -> (Option<String>, Vec<BlockShape>) {
    (
        page.properties_yaml().map(str::to_owned),
        shape_of_blocks(page.blocks()),
    )
}

fn parse(text: &str) -> ParsedPage {
    PageMarkdownFormat.parse_page_text(text.to_owned(), &BlockKeySource::new())
}

/// Asserts that a page source is the source of a new read of its text: the same blocks in the
/// same ranges.
fn assert_source_reads_back(source: &PageSource, page: &Page) {
    let read_again = parse(source.text());
    assert_eq!(
        shape_of_page(read_again.page()),
        shape_of_page(page),
        "the text does not read back as the page:\n{:?}",
        source.text()
    );
    let ranges = |source: &PageSource| -> Vec<Range<usize>> {
        source
            .block_ranges()
            .iter()
            .map(|block_range| block_range.byte_range())
            .collect()
    };
    assert_eq!(
        ranges(source),
        ranges(read_again.source()),
        "the ranges of the writer are not the ranges of a new read:\n{:?}",
        source.text()
    );
}

/// Returns each block of the page with the path of indexes to it.
fn block_paths(blocks: &[Block], path: &mut Vec<usize>, paths: &mut Vec<Vec<usize>>) {
    for (index, block) in blocks.iter().enumerate() {
        path.push(index);
        paths.push(path.clone());
        block_paths(block.child_blocks(), path, paths);
        path.pop();
    }
}

fn block_at_mut<'page>(blocks: &'page mut [Block], path: &[usize]) -> &'page mut Block {
    let (first, rest) = path.split_first().expect("a path has one index or more");
    let block = &mut blocks[*first];
    if rest.is_empty() {
        block
    } else {
        block_at_mut(block.child_blocks_mut(), rest)
    }
}

/// The characters of a blank line in a gap: line endings, indents, and quote marks.
const BLANK_LINE_CHARACTERS: [char; 5] = ['\r', '\n', ' ', '\t', '>'];

fn without_blank_end(text: &str) -> &str {
    text.trim_end_matches(BLANK_LINE_CHARACTERS)
}

fn without_blank_start(text: &str) -> &str {
    text.trim_start_matches(BLANK_LINE_CHARACTERS)
}

/// Opens and saves a file with no change, then writes the full page again.
fn check_open_and_save(text: &str) {
    let parsed = parse(text);
    assert_eq!(parsed.source().text(), text);
    let saved = PageMarkdownFormat.write_page_changes(parsed.source(), parsed.page(), &[]);
    assert_eq!(saved.text(), text, "an open and a save changed the file");

    let replaced =
        PageMarkdownFormat.write_page_changes(parsed.source(), parsed.page(), &[PageChange::PageReplaced]);
    assert_source_reads_back(&replaced, parsed.page());
}

/// Changes each block to a new text, one at a time, and examines the bytes around it.
fn check_change_of_each_block(text: &str) {
    let parsed = parse(text);
    let mut paths = Vec::new();
    block_paths(parsed.page().blocks(), &mut Vec::new(), &mut paths);
    for (position, path) in paths.iter().enumerate() {
        let mut page = parsed.page().clone();
        let block = block_at_mut(page.blocks_mut(), path);
        let key = block.key();
        let old_range = parsed.source().block_ranges()[position].byte_range();
        assert_eq!(parsed.source().block_ranges()[position].block(), key);
        let new_text = InlineText::from_plain_text("Changed text");
        let changed = match block.content_mut() {
            BlockContent::Text(text)
            | BlockContent::Heading { text, .. }
            | BlockContent::BulletedListItem(text)
            | BlockContent::NumberedListItem(text)
            | BlockContent::ToDo { text, .. }
            | BlockContent::Quote(text) => {
                *text = new_text;
                true
            }
            BlockContent::Toggle { title, .. }
            | BlockContent::ToggleHeading { title, .. }
            | BlockContent::Callout { title, .. } => {
                *title = new_text;
                true
            }
            _ => false,
        };
        if !changed {
            continue;
        }
        let source = PageMarkdownFormat.write_page_changes(
            parsed.source(),
            &page,
            &[PageChange::BlockContentChanged(key)],
        );
        assert_source_reads_back(&source, &page);
        // The writer can add a blank line next to the block when the old gap is shorter than a
        // separator. Without it, `text\n---` is a heading. No other byte can change.
        let new_range = source.block_ranges()[position].byte_range();
        assert_eq!(
            without_blank_end(&source.text()[..new_range.start]),
            without_blank_end(&text[..old_range.start]),
            "the bytes before the changed block changed:\n{text:?}\n{:?}",
            source.text()
        );
        assert_eq!(
            without_blank_start(&source.text()[new_range.end..]),
            without_blank_start(&text[old_range.end..]),
            "the bytes after the changed block changed:\n{text:?}\n{:?}",
            source.text()
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn open_and_save_keeps_each_fuzzer_file(seed in any::<u64>()) {
        check_open_and_save(&random_fuzz_file_markdown(Seed::new(seed)));
    }

    #[test]
    fn change_of_one_block_keeps_all_other_bytes(seed in any::<u64>()) {
        check_change_of_each_block(&random_fuzz_file_markdown(Seed::new(seed)));
    }

    #[test]
    fn read_of_random_text_does_not_panic(text in "[-#>*_`\\[\\]!|^~=0-9a-c \t\r\n\u{feff}\0é]{0,80}") {
        check_open_and_save(&text);
    }
}

#[test]
fn empty_text_blocks_stay_after_a_write_of_a_new_page() {
    let block_keys = BlockKeySource::new();
    let text_block = |text: &str| {
        Block::new(
            block_keys.make_block_key(),
            BlockContent::Text(InlineText::from_plain_text(text)),
        )
    };
    let page = Page::new(
        None,
        vec![text_block(""), text_block("a"), text_block(""), text_block(""), text_block("b"), text_block("")],
    );
    let source = PageMarkdownFormat.write_page_changes(&PageSource::default(), &page, &[PageChange::PageReplaced]);
    assert_source_reads_back(&source, &page);
}
