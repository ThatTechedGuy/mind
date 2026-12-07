//! The read of a page text into a page with the range of each block, and the reuse of block keys.

use std::collections::HashMap;
use std::ops::Range;

use comrak::{Arena, parse_document};

use crate::contract::blocks::{Block, BlockContent, BlockKey, BlockKeySource};
use crate::contract::page_markdown::{PageTextParser, ParsedPage};
use crate::contract::page_sources::{BlockSourceRange, PageSource};
use crate::contract::pages::Page;
use crate::markdown::PageMarkdownFormat;
use crate::markdown::block_reader::{BodyReader, ReadBlock};
use crate::markdown::comrak_options::page_text_options;
use crate::markdown::front_matter::find_page_top;
use crate::markdown::layout::GapStart;

impl PageTextParser for PageMarkdownFormat {
    fn parse_page_text(&self, page_text: String, block_keys: &BlockKeySource) -> ParsedPage {
        let (properties_yaml, read_blocks) = read_page_text(&page_text);
        let mut make_key = |_: &Range<usize>| block_keys.make_block_key();
        make_parsed_page(page_text, properties_yaml, read_blocks, &mut make_key)
    }

    fn parse_changed_page_text(
        &self,
        page_text: String,
        source_before: &PageSource,
        block_keys: &BlockKeySource,
    ) -> ParsedPage {
        let (properties_yaml, read_blocks) = read_page_text(&page_text);
        let mut key_finder = KeyFinder::new(source_before);
        let mut make_key = |byte_range: &Range<usize>| {
            key_finder
                .find_key(&page_text[byte_range.clone()])
                .unwrap_or_else(|| block_keys.make_block_key())
        };
        make_parsed_page(page_text.clone(), properties_yaml, read_blocks, &mut make_key)
    }
}

/// Reads the page properties and the blocks of a page text.
///
/// If the text has a NUL character, or if a block range is not correct, the body is one raw
/// block. `comrak` puts U+FFFD in the place of NUL, thus the positions after it move.
fn read_page_text(text: &str) -> (Option<String>, Vec<ReadBlock>) {
    let page_top = find_page_top(text);
    let properties_yaml = page_top
        .properties_yaml
        .clone()
        .map(|yaml_range| text[yaml_range].to_owned());
    let first_gap = match properties_yaml {
        Some(_) => GapStart::Properties,
        None => GapStart::PageStart,
    };
    let body = page_top.body_start..text.len();
    let read_blocks = if text.contains('\0') {
        None
    } else {
        let arena = Arena::new();
        let document = parse_document(&arena, &text[body.clone()], &page_text_options());
        BodyReader::new(text, body.start)
            .read_body(document, first_gap)
            .filter(|blocks| are_ranges_correct(blocks, &body))
    };
    let blocks = read_blocks.unwrap_or_else(|| read_raw_body(text, body));
    (properties_yaml, blocks)
}

/// Returns `true` if each range is in its parent range and after the range of the block before it.
fn are_ranges_correct(blocks: &[ReadBlock], area: &Range<usize>) -> bool {
    let mut previous_end = area.start;
    for block in blocks {
        let byte_range = &block.byte_range;
        if byte_range.start < previous_end || byte_range.end > area.end {
            return false;
        }
        if !are_ranges_correct(&block.child_blocks, byte_range) {
            return false;
        }
        previous_end = byte_range.end;
    }
    true
}

/// Makes the full body one raw block, without the blank lines at its two ends.
fn read_raw_body(text: &str, body: Range<usize>) -> Vec<ReadBlock> {
    let body_text = &text[body.clone()];
    let trimmed_end = body_text.trim_end();
    let trimmed = trimmed_end.trim_start_matches(['\r', '\n']);
    if trimmed.trim().is_empty() {
        return Vec::new();
    }
    let start = body.start + trimmed_end.len() - trimmed.len();
    vec![ReadBlock {
        content: BlockContent::RawMarkdown(trimmed.to_owned()),
        block_id: None,
        byte_range: start..start + trimmed.len(),
        child_blocks: Vec::new(),
    }]
}

/// Gives a key to each block, in the order of the page, and makes the parsed page.
fn make_parsed_page(
    page_text: String,
    properties_yaml: Option<String>,
    read_blocks: Vec<ReadBlock>,
    make_key: &mut dyn FnMut(&Range<usize>) -> BlockKey,
) -> ParsedPage {
    let mut block_ranges = Vec::new();
    let blocks = make_blocks(read_blocks, make_key, &mut block_ranges);
    let source = PageSource::new(page_text, block_ranges)
        .expect("the reader examines each range before it makes the page");
    ParsedPage::new(Page::new(properties_yaml, blocks), source)
}

fn make_blocks(
    read_blocks: Vec<ReadBlock>,
    make_key: &mut dyn FnMut(&Range<usize>) -> BlockKey,
    block_ranges: &mut Vec<BlockSourceRange>,
) -> Vec<Block> {
    let mut blocks = Vec::with_capacity(read_blocks.len());
    for read_block in read_blocks {
        let key = make_key(&read_block.byte_range);
        block_ranges.push(BlockSourceRange::new(key, read_block.byte_range));
        let child_blocks = make_blocks(read_block.child_blocks, make_key, block_ranges);
        let mut block = Block::new(key, read_block.content).with_child_blocks(child_blocks);
        if let Some(block_id) = read_block.block_id {
            block = block.with_block_id(block_id);
        }
        blocks.push(block);
    }
    blocks
}

/// Finds the old key of a block with the same bytes, in the order of the old page.
///
/// For each new block, it takes the first old block with equal bytes after the last old block
/// that it took. Thus two blocks with keys stay in the same order.
struct KeyFinder<'source> {
    old_keys: Vec<BlockKey>,
    positions_of_bytes: HashMap<&'source str, Vec<usize>>,
    next_position: usize,
}

impl<'source> KeyFinder<'source> {
    fn new(source_before: &'source PageSource) -> Self {
        let mut positions_of_bytes: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut old_keys = Vec::with_capacity(source_before.block_ranges().len());
        for (position, block_range) in source_before.block_ranges().iter().enumerate() {
            let bytes = &source_before.text()[block_range.byte_range()];
            positions_of_bytes.entry(bytes).or_default().push(position);
            old_keys.push(block_range.block());
        }
        Self {
            old_keys,
            positions_of_bytes,
            next_position: 0,
        }
    }

    fn find_key(&mut self, bytes: &str) -> Option<BlockKey> {
        let positions = self.positions_of_bytes.get(bytes)?;
        let index = positions.partition_point(|position| *position < self.next_position);
        let position = *positions.get(index)?;
        self.next_position = position + 1;
        Some(self.old_keys[position])
    }
}
