//! The write of the changes of a page into its page text.
//!
//! The writer walks the new page. It copies the old bytes of each kept block and each kept gap,
//! and it writes only the blocks that changed. The walk also gives the new range of each block.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::contract::blocks::{Block, BlockContent, BlockKey, ToDoState};
use crate::contract::inlines::InlineText;
use crate::contract::operations::PageChange;
use crate::contract::page_markdown::PageTextWriter;
use crate::contract::page_sources::{BlockSourceRange, PageSource};
use crate::contract::pages::Page;
use crate::markdown::PageMarkdownFormat;
use crate::markdown::block_writer::{
    self, BlockLines, write_block_content, write_callout_line, write_child_indent,
    write_paragraph_text,
};
use crate::markdown::front_matter::{byte_order_mark, find_page_top};
use crate::markdown::layout::{
    GapStart, base_line_endings, blank_line_prefix, continuation_prefix,
    count_line_endings, is_blank_gap, is_empty_text_block, line_start,
};

impl PageTextWriter for PageMarkdownFormat {
    fn write_page_changes(
        &self,
        source: &PageSource,
        page: &Page,
        changes: &[PageChange],
    ) -> PageSource {
        if changes.is_empty() {
            return source.clone();
        }
        PageWriter::new(source, changes).write_page(page)
    }
}

/// One block of the old page text, found from the block ranges of the page source.
struct OldBlock {
    key: BlockKey,
    byte_range: Range<usize>,
    parent: Option<usize>,
    sibling_position: usize,
    child_blocks: Vec<usize>,
    /// The index after the last block of the subtree of this block.
    subtree_end: usize,
}

/// The old page text with the tree of its blocks.
struct OldPage<'source> {
    text: &'source str,
    blocks: Vec<OldBlock>,
    top_level_blocks: Vec<usize>,
    index_of_key: HashMap<BlockKey, usize>,
}

impl<'source> OldPage<'source> {
    /// Finds the tree of the blocks. A range that is in the range of a block before it is a
    /// child range, because the page source gives the ranges in the order of the page.
    fn new(source: &'source PageSource) -> Self {
        let mut blocks: Vec<OldBlock> = Vec::with_capacity(source.block_ranges().len());
        let mut top_level_blocks = Vec::new();
        let mut open_blocks: Vec<usize> = Vec::new();
        for (index, block_range) in source.block_ranges().iter().enumerate() {
            let byte_range = block_range.byte_range();
            while let Some(&open) = open_blocks.last() {
                if contains_range(&blocks[open].byte_range, &byte_range) {
                    break;
                }
                blocks[open].subtree_end = index;
                open_blocks.pop();
            }
            let parent = open_blocks.last().copied();
            let siblings = match parent {
                Some(parent) => &mut blocks[parent].child_blocks,
                None => &mut top_level_blocks,
            };
            let sibling_position = siblings.len();
            siblings.push(index);
            blocks.push(OldBlock {
                key: block_range.block(),
                byte_range,
                parent,
                sibling_position,
                child_blocks: Vec::new(),
                subtree_end: index + 1,
            });
            open_blocks.push(index);
        }
        for open in open_blocks {
            blocks[open].subtree_end = blocks.len();
        }
        let index_of_key = blocks
            .iter()
            .enumerate()
            .map(|(index, block)| (block.key, index))
            .collect();
        Self {
            text: source.text(),
            blocks,
            top_level_blocks,
            index_of_key,
        }
    }

    /// Returns the bytes of the gap before position `position` of a list of old blocks.
    ///
    /// Position 0 is the start of the list area, and position `members.len()` is the gap
    /// before the end of the area.
    fn gap_range(&self, list: &OldList, position: usize) -> Range<usize> {
        let start = match position {
            0 => list.area.start,
            _ => self.blocks[list.members[position - 1]].byte_range.end,
        };
        let end = match list.members.get(position) {
            Some(&member) => self.blocks[member].byte_range.start,
            None => list.area.end,
        };
        start..end
    }
}

/// Returns `true` if `inner` is in `outer`. An empty range is in a block only before its end.
fn contains_range(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    !outer.is_empty() && outer.start <= inner.start && inner.end <= outer.end && inner.start < outer.end
}

/// The old blocks of one list: the top level or the child blocks of one block.
#[derive(Clone)]
struct OldList {
    parent: Option<usize>,
    members: Vec<usize>,
    area: Range<usize>,
}

/// One list of blocks in the new page, and where it is.
struct SiblingList<'page> {
    blocks: &'page [Block],
    old_list: OldList,
    /// `false` when no new block can keep the bytes of an old block of the list.
    can_keep_old_bytes: bool,
    first_gap: GapStart<'page>,
    is_top_level: bool,
    prefix: String,
}

/// The number of line endings that a gap can have, and the number for a new gap.
#[derive(Debug, Clone, Copy)]
struct GapLineEndings {
    minimum: usize,
    maximum: usize,
    new_gap: usize,
}

impl GapLineEndings {
    fn exact(count: usize) -> Self {
        Self {
            minimum: count,
            maximum: count,
            new_gap: count,
        }
    }

    fn accepts(self, count: usize) -> bool {
        self.minimum <= count && count <= self.maximum
    }
}

struct PageWriter<'source> {
    old: OldPage<'source>,
    content_changed: HashSet<BlockKey>,
    /// The blocks that are new or at a different position.
    placed: HashSet<BlockKey>,
    is_page_replaced: bool,
    is_properties_changed: bool,
    line_ending: &'static str,
    output: String,
    block_ranges: Vec<BlockSourceRange>,
}

impl<'source> PageWriter<'source> {
    fn new(source: &'source PageSource, changes: &[PageChange]) -> Self {
        let mut writer = Self {
            old: OldPage::new(source),
            content_changed: HashSet::new(),
            placed: HashSet::new(),
            is_page_replaced: false,
            is_properties_changed: false,
            line_ending: if source.text().contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            },
            output: String::with_capacity(source.text().len() + 64),
            block_ranges: Vec::with_capacity(source.block_ranges().len()),
        };
        for change in changes {
            match change {
                PageChange::BlockInserted(key) | PageChange::BlockMoved(key) => {
                    writer.placed.insert(*key);
                }
                PageChange::BlockContentChanged(key) => {
                    writer.content_changed.insert(*key);
                }
                PageChange::BlockRemoved(_) => {}
                PageChange::PropertiesChanged => writer.is_properties_changed = true,
                PageChange::PageReplaced => writer.is_page_replaced = true,
            }
        }
        writer
    }

    fn write_page(mut self, page: &Page) -> PageSource {
        let old_text = self.old.text;
        let old_top = find_page_top(old_text);
        if self.is_page_replaced || self.is_properties_changed {
            self.output.push_str(byte_order_mark(old_text));
            if let Some(properties_yaml) = page.properties_yaml() {
                self.write_properties(properties_yaml);
            }
        } else {
            self.output.push_str(&old_text[..old_top.body_start]);
        }
        let first_gap = match page.properties_yaml() {
            Some(_) => GapStart::Properties,
            None => GapStart::PageStart,
        };
        let top_level = SiblingList {
            blocks: page.blocks(),
            old_list: OldList {
                parent: None,
                members: self.old.top_level_blocks.clone(),
                area: old_top.body_start..old_text.len(),
            },
            can_keep_old_bytes: !self.is_page_replaced,
            first_gap,
            is_top_level: true,
            prefix: String::new(),
        };
        self.write_siblings(&top_level);
        if page.properties_yaml().is_none() {
            self.change_first_divider_to_stars(page);
        }
        PageSource::new(self.output, self.block_ranges)
            .expect("the writer gives each block a range of the text that it wrote")
    }

    /// Writes the page properties between two `---` lines.
    fn write_properties(&mut self, properties_yaml: &str) {
        self.output.push_str("---");
        self.output.push_str(self.line_ending);
        if properties_yaml.is_empty() {
            // `---` on two lines with nothing between them is two dividers, not properties.
            self.output.push_str(self.line_ending);
        } else {
            self.output.push_str(properties_yaml);
            if !properties_yaml.ends_with(['\n', '\r']) {
                self.output.push_str(self.line_ending);
            }
        }
        self.output.push_str("---");
    }

    /// Changes a first divider `---` to `***` if the text after it reads as page properties.
    fn change_first_divider_to_stars(&mut self, page: &Page) {
        let page_top = find_page_top(&self.output);
        let is_first_divider = matches!(
            page.blocks().first().map(Block::content),
            Some(BlockContent::Divider)
        );
        let divider_start = byte_order_mark(&self.output).len();
        let is_at_body_start = self
            .block_ranges
            .first()
            .is_some_and(|first| first.byte_range() == (divider_start..divider_start + 3));
        if page_top.properties_yaml.is_some() && is_first_divider && is_at_body_start {
            self.output
                .replace_range(divider_start..divider_start + 3, "***");
        }
    }

    /// Writes a list of blocks and the gaps between them.
    fn write_siblings(&mut self, list: &SiblingList<'_>) {
        let old_positions: Vec<Option<usize>> = list
            .blocks
            .iter()
            .map(|block| self.find_old_position(block.key(), list))
            .collect();
        let last_written_block = list
            .blocks
            .iter()
            .rposition(|block| !is_empty_text_block(block));
        let mut copied_gaps = vec![false; list.old_list.members.len() + 1];
        let mut previous = None;
        for (index, block) in list.blocks.iter().enumerate() {
            let is_after_last_written = last_written_block.is_none_or(|last| index > last);
            if !list.is_top_level && is_after_last_written {
                // An empty text block at the end of a container has no Markdown form.
                let position = self.output.len();
                self.block_ranges
                    .push(BlockSourceRange::new(block.key(), position..position));
                continue;
            }
            self.write_gap(list, &old_positions, previous, Some(index), &mut copied_gaps);
            let list_number = 1 + list.blocks[..index]
                .iter()
                .rev()
                .take_while(|before| matches!(before.content(), BlockContent::NumberedListItem(_)))
                .count();
            match old_positions[index] {
                Some(position) => {
                    let old_block = list.old_list.members[position];
                    self.write_kept_block(block, old_block, list_number);
                }
                None => self.write_new_block(block, list_number),
            }
            previous = Some(index);
        }
        let last = previous;
        if list.is_top_level {
            let end_is_copied = self.is_old_gap_kept(list, &old_positions, last, None);
            copied_gaps[list.old_list.members.len()] = end_is_copied;
            self.write_lost_gap_texts(list, &copied_gaps);
        }
        self.write_gap(list, &old_positions, last, None, &mut copied_gaps);
    }

    /// Returns the position of a block in the old list, if it can keep its old bytes there.
    fn find_old_position(&self, key: BlockKey, list: &SiblingList<'_>) -> Option<usize> {
        if !list.can_keep_old_bytes || self.placed.contains(&key) {
            return None;
        }
        let old_block = &self.old.blocks[*self.old.index_of_key.get(&key)?];
        (old_block.parent == list.old_list.parent).then_some(old_block.sibling_position)
    }

    /// Returns the old gap between two new neighbours, if they were neighbours in the old list.
    ///
    /// `None` for `previous` is the start of the list, and `None` for `next` is its end.
    fn find_old_gap(
        &self,
        list: &SiblingList<'_>,
        old_positions: &[Option<usize>],
        previous: Option<usize>,
        next: Option<usize>,
    ) -> Option<(usize, Range<usize>)> {
        if !list.can_keep_old_bytes {
            return None;
        }
        let previous_position = match previous {
            None => 0,
            Some(index) => old_positions[index]? + 1,
        };
        let next_position = match next {
            None => list.old_list.members.len() + 1,
            Some(index) => old_positions[index]? + 1,
        };
        (next_position == previous_position + 1).then(|| {
            let range = self.old.gap_range(&list.old_list, previous_position);
            (previous_position, range)
        })
    }

    fn is_old_gap_kept(
        &self,
        list: &SiblingList<'_>,
        old_positions: &[Option<usize>],
        previous: Option<usize>,
        next: Option<usize>,
    ) -> bool {
        let Some((_, range)) = self.find_old_gap(list, old_positions, previous, next) else {
            return false;
        };
        // A gap between two blocks that keep their bytes stays as it is, also when it has
        // fewer line endings than a separator: `comrak` read the two blocks from it.
        let is_written = |index: usize| {
            old_positions[index].is_none() || self.content_changed.contains(&list.blocks[index].key())
        };
        let touches_written_block = previous.into_iter().chain(next).any(is_written);
        let gap = &self.old.text[range];
        !touches_written_block
            || !is_blank_gap(gap)
            || gap_line_endings(list, previous, next).accepts(count_line_endings(gap))
    }

    /// Writes the gap between two neighbours: the old bytes if they fit, or a new separator.
    fn write_gap(
        &mut self,
        list: &SiblingList<'_>,
        old_positions: &[Option<usize>],
        previous: Option<usize>,
        next: Option<usize>,
        copied_gaps: &mut [bool],
    ) {
        if self.is_old_gap_kept(list, old_positions, previous, next) {
            if let Some((position, range)) = self.find_old_gap(list, old_positions, previous, next)
            {
                copied_gaps[position] = true;
                self.output.push_str(&self.old.text[range]);
                return;
            }
        }
        let line_endings = gap_line_endings(list, previous, next).new_gap;
        let next_is_written = next.is_some_and(|index| !is_empty_text_block(&list.blocks[index]));
        for line in 0..line_endings {
            self.output.push_str(self.line_ending);
            let is_last_line = line + 1 == line_endings;
            self.output.push_str(if is_last_line && next_is_written {
                &list.prefix
            } else {
                blank_line_prefix(&list.prefix)
            });
        }
    }

    /// Writes the text of each top-level gap that the walk did not copy, after the last block.
    ///
    /// Such a gap holds link reference definitions or footnotes. Their position in the page has
    /// no effect, thus the writer keeps their bytes at the end and loses no text.
    fn write_lost_gap_texts(&mut self, list: &SiblingList<'_>, copied_gaps: &[bool]) {
        for (position, is_copied) in copied_gaps.iter().enumerate() {
            let gap = &self.old.text[self.old.gap_range(&list.old_list, position)];
            if *is_copied || is_blank_gap(gap) {
                continue;
            }
            if !self.output.is_empty() {
                self.output.push_str(self.line_ending);
                self.output.push_str(self.line_ending);
            }
            self.output.push_str(gap.trim());
        }
    }

    /// Writes a block that was in the same list of the old page.
    fn write_kept_block(&mut self, block: &Block, old_block: usize, list_number: usize) {
        if self.is_subtree_unchanged(block, old_block) {
            self.copy_subtree(old_block);
            return;
        }
        let has_child_blocks = !block.child_blocks().is_empty()
            && !self.old.blocks[old_block].child_blocks.is_empty();
        if has_child_blocks && let Some(head) = self.write_kept_head(block, old_block) {
            self.write_head_and_kept_child_blocks(block, old_block, &head);
            return;
        }
        self.write_new_block(block, list_number);
    }

    /// Returns `true` if a block and all its child blocks keep their old bytes.
    fn is_subtree_unchanged(&self, block: &Block, old_block: usize) -> bool {
        let old = &self.old.blocks[old_block];
        if self.content_changed.contains(&block.key())
            || self.placed.contains(&block.key())
            || old.key != block.key()
            || old.child_blocks.len() != block.child_blocks().len()
        {
            return false;
        }
        block
            .child_blocks()
            .iter()
            .zip(&old.child_blocks)
            .all(|(child, &old_child)| self.is_subtree_unchanged(child, old_child))
    }

    /// Copies the old bytes of a block and its child blocks, and moves their ranges.
    fn copy_subtree(&mut self, old_block: usize) {
        let old_range = self.old.blocks[old_block].byte_range.clone();
        let new_start = self.output.len();
        self.output.push_str(&self.old.text[old_range.clone()]);
        for old in &self.old.blocks[old_block..self.old.blocks[old_block].subtree_end] {
            let start = old.byte_range.start - old_range.start + new_start;
            let end = old.byte_range.end - old_range.start + new_start;
            self.block_ranges
                .push(BlockSourceRange::new(old.key, start..end));
        }
    }

    /// Returns the old head of a block, or its new head when the block changed.
    ///
    /// Returns `None` if the new head needs a different indent for the child blocks. Then the
    /// writer writes the full block again.
    fn write_kept_head(&self, block: &Block, old_block: usize) -> Option<String> {
        let old_text = self.old.text;
        let old = &self.old.blocks[old_block];
        let head_range = old.byte_range.start..self.find_old_head_end(old_block);
        let old_head = &old_text[head_range.clone()];
        if !self.content_changed.contains(&block.key()) {
            return Some(old_head.to_owned());
        }
        let old_shape = HeadShape::from_head(old_head)?;
        let new_shape = HeadShape::from_content(block.content())?;
        if old_shape.kind != new_shape.kind {
            return None;
        }
        if new_shape.kind == HeadKind::Callout {
            return Some(write_callout_line(block.content(), block.block_id()));
        }
        let new_text = new_shape.text?;
        let text_start = old_shape.text_start;
        let old_text_is_empty = old_head[text_start..].trim().is_empty();
        if old_text_is_empty != new_text.text().is_empty() {
            return None;
        }
        let mut head = old_head.to_owned();
        if let (Some(box_position), Some(is_done)) = (old_shape.box_position, new_shape.is_done) {
            let old_symbol = &old_head[box_position..=box_position];
            let symbol = match (is_done, old_symbol) {
                (true, "X") => "X",
                (true, _) => "x",
                (false, _) => " ",
            };
            head.replace_range(box_position..=box_position, symbol);
        }
        if old_text_is_empty {
            return Some(head);
        }
        let prefix = continuation_prefix(old_text, head_range.start + text_start);
        let lines = BlockLines {
            line_ending: self.line_ending,
            prefix: &prefix,
        };
        head.truncate(text_start);
        head.push_str(&write_paragraph_text(new_text, block.block_id(), &lines));
        Some(head)
    }

    /// Returns the end of the head of an old block with child blocks: the end of the last line
    /// before the first child block that is not blank.
    fn find_old_head_end(&self, old_block: usize) -> usize {
        let old = &self.old.blocks[old_block];
        let first_child_start = self.old.blocks[old.child_blocks[0]].byte_range.start;
        let text = self.old.text;
        let mut end = line_start(text, first_child_start).max(old.byte_range.start);
        loop {
            let content_end = text[..end]
                .strip_suffix("\r\n")
                .or_else(|| text[..end].strip_suffix(['\r', '\n']))
                .map_or(end, str::len);
            let line = line_start(text, content_end).max(old.byte_range.start);
            let is_blank = text[line..content_end]
                .bytes()
                .all(|byte| matches!(byte, b' ' | b'\t' | b'>'));
            if line == old.byte_range.start || !is_blank {
                return content_end;
            }
            end = line;
        }
    }

    fn write_head_and_kept_child_blocks(&mut self, block: &Block, old_block: usize, head: &str) {
        let old = &self.old.blocks[old_block];
        let head_end = self.find_old_head_end(old_block);
        let start = self.output.len();
        self.output.push_str(head);
        let range_index = self.block_ranges.len();
        self.block_ranges
            .push(BlockSourceRange::new(block.key(), start..start));
        let first_written_child = old
            .child_blocks
            .iter()
            .map(|&child| &self.old.blocks[child])
            .find(|child| !child.byte_range.is_empty())
            .unwrap_or(&self.old.blocks[old.child_blocks[0]]);
        let prefix = continuation_prefix(self.old.text, first_written_child.byte_range.start);
        let child_list = SiblingList {
            blocks: block.child_blocks(),
            old_list: OldList {
                parent: Some(old_block),
                members: old.child_blocks.clone(),
                area: head_end..old.byte_range.end,
            },
            can_keep_old_bytes: true,
            first_gap: GapStart::Head(block.content()),
            is_top_level: false,
            prefix,
        };
        self.write_siblings(&child_list);
        let end = self.output.len();
        self.block_ranges[range_index] = BlockSourceRange::new(block.key(), start..end);
    }

    /// Writes a block and all its child blocks in the forms of tech plan section 2.
    fn write_new_block(&mut self, block: &Block, list_number: usize) {
        let start = self.output.len();
        let range_index = self.block_ranges.len();
        self.block_ranges
            .push(BlockSourceRange::new(block.key(), start..start));
        if is_empty_text_block(block) {
            return;
        }
        let prefix = continuation_prefix(&self.output, start);
        let lines = BlockLines {
            line_ending: self.line_ending,
            prefix: &prefix,
        };
        let content = block.content();
        let block_markdown = write_block_content(content, block.block_id(), list_number, &lines);
        self.output.push_str(&block_markdown);
        if !block.child_blocks().is_empty() {
            let child_list = SiblingList {
                blocks: block.child_blocks(),
                old_list: OldList {
                    parent: None,
                    members: Vec::new(),
                    area: 0..0,
                },
                can_keep_old_bytes: false,
                first_gap: GapStart::Head(content),
                is_top_level: false,
                prefix: prefix.clone() + &write_child_indent(content, list_number),
            };
            self.write_siblings(&child_list);
        }
        let end = self.output.len();
        self.block_ranges[range_index] = BlockSourceRange::new(block.key(), start..end);
        let block_id_paragraph = block
            .block_id()
            .filter(|_| block_writer::has_no_block_id_form(content))
            .and_then(block_writer::write_block_id_paragraph);
        if let Some(block_id_paragraph) = block_id_paragraph {
            self.output.push_str(self.line_ending);
            self.output.push_str(blank_line_prefix(&prefix));
            self.output.push_str(self.line_ending);
            self.output.push_str(&prefix);
            self.output.push_str(&block_id_paragraph);
        }
    }
}

/// Returns the line endings that the reader needs in the gap between two neighbours.
///
/// The reader reads each pair of line endings after the base count as one empty text block.
/// Thus a gap before an empty text block has an exact count.
fn gap_line_endings(
    list: &SiblingList<'_>,
    previous: Option<usize>,
    next: Option<usize>,
) -> GapLineEndings {
    let is_empty = |index: usize| is_empty_text_block(&list.blocks[index]);
    let previous_is_empty = previous.is_some_and(is_empty);
    let gap_start = previous.map_or(list.first_gap, |index| {
        GapStart::Block(list.blocks[index].content())
    });
    match next {
        Some(next) if is_empty(next) => {
            if previous_is_empty {
                return GapLineEndings::exact(2);
            }
            let next_written = list.blocks[next..]
                .iter()
                .find(|block| !is_empty_text_block(block))
                .map(Block::content);
            GapLineEndings::exact(base_line_endings(gap_start, next_written))
        }
        None if !list.is_top_level => GapLineEndings {
            minimum: 0,
            maximum: usize::MAX,
            new_gap: 0,
        },
        _ if previous_is_empty => GapLineEndings {
            minimum: 2,
            maximum: 3,
            new_gap: 2,
        },
        None => {
            let base = base_line_endings(gap_start, None);
            GapLineEndings {
                minimum: 0,
                maximum: base + 1,
                new_gap: base,
            }
        }
        Some(next) => {
            let base = base_line_endings(gap_start, Some(list.blocks[next].content()));
            GapLineEndings {
                minimum: base,
                maximum: base + 1,
                new_gap: base,
            }
        }
    }
}

/// The kinds of head that can change and keep the bytes of the child blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeadKind {
    BulletedListItem,
    NumberedListItem,
    ToDo,
    Quote,
    /// A toggle, a toggle heading, or a callout. The head is the full first line.
    Callout,
}

/// The kind of a head, and where its text starts.
struct HeadShape<'content> {
    kind: HeadKind,
    /// The offset of the text in the old head.
    text_start: usize,
    /// The offset of the symbol in the box of an old to-do.
    box_position: Option<usize>,
    /// The text of a new head.
    text: Option<&'content InlineText>,
    /// The state of a new to-do.
    is_done: Option<bool>,
}

impl<'content> HeadShape<'content> {
    /// Reads the kind of an old head from its first bytes.
    fn from_head(head: &str) -> Option<Self> {
        let skip_spaces = |offset: usize| {
            offset + head[offset..].len() - head[offset..].trim_start_matches([' ', '\t']).len()
        };
        let shape = |kind, text_start, box_position| HeadShape {
            kind,
            text_start,
            box_position,
            text: None,
            is_done: None,
        };
        let first_byte = *head.as_bytes().first()?;
        if first_byte == b'>' {
            let after_mark = skip_spaces(1);
            return Some(if head[after_mark..].starts_with("[!") {
                shape(HeadKind::Callout, after_mark, None)
            } else {
                shape(HeadKind::Quote, after_mark, None)
            });
        }
        if first_byte.is_ascii_digit() {
            let digits = head.bytes().take_while(u8::is_ascii_digit).count();
            return Some(shape(HeadKind::NumberedListItem, skip_spaces(digits + 1), None));
        }
        if !matches!(first_byte, b'-' | b'*' | b'+') {
            return None;
        }
        let after_marker = skip_spaces(1);
        let task_box = head.get(after_marker..after_marker + 3);
        let is_to_do = matches!(task_box, Some("[ ]" | "[x]" | "[X]"))
            && head[after_marker + 3..]
                .chars()
                .next()
                .is_none_or(|character| matches!(character, ' ' | '\t' | '\r' | '\n'));
        Some(if is_to_do {
            shape(HeadKind::ToDo, skip_spaces(after_marker + 3), Some(after_marker + 1))
        } else {
            shape(HeadKind::BulletedListItem, after_marker, None)
        })
    }

    /// Gives the kind and the text of a new head.
    fn from_content(content: &'content BlockContent) -> Option<Self> {
        let (kind, text, is_done) = match content {
            BlockContent::BulletedListItem(text) => (HeadKind::BulletedListItem, Some(text), None),
            BlockContent::NumberedListItem(text) => (HeadKind::NumberedListItem, Some(text), None),
            BlockContent::ToDo { state, text } => (
                HeadKind::ToDo,
                Some(text),
                Some(*state == ToDoState::Done),
            ),
            BlockContent::Quote(text) => (HeadKind::Quote, Some(text), None),
            BlockContent::Toggle { .. }
            | BlockContent::ToggleHeading { .. }
            | BlockContent::Callout { .. } => (HeadKind::Callout, None, None),
            _ => return None,
        };
        Some(Self {
            kind,
            text_start: 0,
            box_position: None,
            text,
            is_done,
        })
    }
}
