//! The conversion of the `comrak` nodes of a page body into blocks, with the byte range of each.
//!
//! A node with no exact Mind form becomes a raw block. If a raw block in a container cannot keep
//! its bytes, the container becomes a raw block.

use std::ops::Range;

use comrak::nodes::{
    CalloutFold, ListType, Node, NodeCallout, NodeTable, NodeValue, Sourcepos, TableAlignment,
};

use crate::contract::blocks::{
    BlockContent, BlockId, CalloutType, HeadingLevel, ToDoState, ToggleState,
};
use crate::contract::inlines::InlineText;
use crate::contract::tables::{Table, TableColumnAlignment};
use crate::markdown::inline_reader::read_inline_text;
use crate::markdown::layout::{
    self, GapStart, base_line_endings, count_line_endings, is_blank_gap, line_content_end,
    offset_after_line_endings,
};

/// One block of a page body before it gets a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadBlock {
    pub(crate) content: BlockContent,
    pub(crate) block_id: Option<BlockId>,
    pub(crate) byte_range: Range<usize>,
    pub(crate) child_blocks: Vec<ReadBlock>,
}

impl ReadBlock {
    fn new(content: BlockContent, byte_range: Range<usize>) -> Self {
        Self {
            content,
            block_id: None,
            byte_range,
            child_blocks: Vec::new(),
        }
    }
}

/// Where a list of blocks is in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockLevel {
    /// The top level of the page. A raw block keeps its exact bytes, and a gap can have text.
    TopLevel,
    /// In a list item, a quote, or a callout.
    Nested,
}

/// The first line or the first paragraph of a block with child blocks.
struct ContainerHead<'node> {
    text: InlineText,
    block_id: Option<BlockId>,
    end: usize,
    child_nodes: Vec<Node<'node>>,
}

/// Reads the nodes of one page body. The body starts at `body_start` in the page text.
pub(crate) struct BodyReader<'text> {
    text: &'text str,
    line_starts: Vec<usize>,
}

impl<'text> BodyReader<'text> {
    /// Makes a reader for the body of `text` that starts at `body_start`.
    pub(crate) fn new(text: &'text str, body_start: usize) -> Self {
        let mut line_starts = vec![body_start];
        let mut offset = body_start;
        while let Some(next_line) = offset_after_line_endings(text, offset, 1) {
            line_starts.push(next_line);
            offset = next_line;
        }
        Self { text, line_starts }
    }

    /// Reads the top-level blocks of `document`, with the empty text blocks in the gaps.
    ///
    /// Returns `None` if a range is not correct. Then the caller makes the body one raw block.
    pub(crate) fn read_body<'node>(
        &self,
        document: Node<'node>,
        first_gap: GapStart<'_>,
    ) -> Option<Vec<ReadBlock>> {
        // `comrak` moves a footnote definition that a text uses to the end of the tree.
        let mut top_level_nodes: Vec<Node<'node>> = document.children().collect();
        top_level_nodes.sort_by_key(|node| {
            let start = node.data.borrow().sourcepos.start;
            (start.line, start.column)
        });
        let blocks = self.read_blocks(top_level_nodes.into_iter(), BlockLevel::TopLevel)?;
        let body = self.line_starts[0]..self.text.len();
        self.add_empty_text_blocks(blocks, first_gap, body, BlockLevel::TopLevel)
    }

    fn read_blocks<'node>(
        &self,
        nodes: impl Iterator<Item = Node<'node>>,
        level: BlockLevel,
    ) -> Option<Vec<ReadBlock>> {
        let mut blocks = Vec::new();
        for node in nodes {
            let list_type = match &node.data.borrow().value {
                NodeValue::List(list) => Some(list.list_type),
                _ => None,
            };
            if let Some(list_type) = list_type {
                for item in node.children() {
                    let block = self.read_item(item, list_type);
                    blocks.push(block.or_else(|| self.read_raw(item, level))?);
                }
            } else {
                let block = self.read_block(node);
                blocks.push(block.or_else(|| self.read_raw(node, level))?);
            }
        }
        Some(blocks)
    }

    /// Returns the bytes of a node in the page text, or `None` if the position is not correct.
    fn byte_range(&self, node: Node<'_>) -> Option<Range<usize>> {
        let sourcepos = node.data.borrow().sourcepos;
        self.byte_range_of(sourcepos)
    }

    fn byte_range_of(&self, sourcepos: Sourcepos) -> Option<Range<usize>> {
        let start_line = *self.line_starts.get(sourcepos.start.line.checked_sub(1)?)?;
        let end_line = *self.line_starts.get(sourcepos.end.line.checked_sub(1)?)?;
        let start = start_line + sourcepos.start.column.checked_sub(1)?;
        let end = end_line + sourcepos.end.column;
        let is_correct = start <= end
            && end <= self.text.len()
            && self.text.is_char_boundary(start)
            && self.text.is_char_boundary(end);
        is_correct.then_some(start..end)
    }

    /// Makes a raw block of a node. In a container, the raw text has no line prefixes.
    fn read_raw(&self, node: Node<'_>, level: BlockLevel) -> Option<ReadBlock> {
        let mut byte_range = self.byte_range(node)?;
        let is_indented_code =
            matches!(&node.data.borrow().value, NodeValue::CodeBlock(code) if !code.fenced);
        if is_indented_code {
            // The range of indented code starts after the indent. Without the indent, the
            // bytes are a paragraph when the writer writes them in a new place.
            byte_range.start = find_code_indent_start(self.text, byte_range.start);
        }
        let source_text = &self.text[byte_range.clone()];
        let raw_text = match level {
            BlockLevel::TopLevel => source_text.to_owned(),
            BlockLevel::Nested => {
                let prefix = layout::continuation_prefix(self.text, byte_range.start);
                remove_line_prefixes(source_text, &prefix)?
            }
        };
        Some(ReadBlock::new(
            BlockContent::RawMarkdown(raw_text),
            byte_range,
        ))
    }

    fn read_block(&self, node: Node<'_>) -> Option<ReadBlock> {
        let byte_range = self.byte_range(node)?;
        let value = node.data.borrow().value.clone();
        match value {
            NodeValue::Paragraph => read_paragraph(node, byte_range),
            NodeValue::Heading(heading) => {
                let level = HeadingLevel::from_number(heading.level)?;
                let block_id = take_block_id(node);
                let text = read_inline_text(&node.children().collect::<Vec<_>>())?;
                let mut block = ReadBlock::new(BlockContent::Heading { level, text }, byte_range);
                block.block_id = block_id;
                Some(block)
            }
            NodeValue::ThematicBreak(_) => Some(ReadBlock::new(BlockContent::Divider, byte_range)),
            NodeValue::CodeBlock(code) if code.fenced => {
                let content = BlockContent::Code {
                    language_name: code.info.clone(),
                    code: read_code_text(&code.literal),
                };
                Some(ReadBlock::new(content, byte_range))
            }
            NodeValue::Table(table) => self.read_table(node, &table, byte_range),
            NodeValue::BlockQuote => self.read_quote(node, byte_range),
            NodeValue::Callout(callout) => self.read_callout(node, &callout, byte_range),
            _ => None,
        }
    }

    fn read_item(&self, item: Node<'_>, list_type: ListType) -> Option<ReadBlock> {
        let byte_range = self.byte_range(item)?;
        let value = item.data.borrow().value.clone();
        let (marker_end, make_content): (usize, fn(InlineText, ToDoState) -> BlockContent) =
            match (value, list_type) {
                (NodeValue::Item(_), ListType::Bullet) => {
                    (byte_range.start + 1, |text, _| BlockContent::BulletedListItem(text))
                }
                (NodeValue::Item(_), ListType::Ordered) => {
                    let digits = self.text[byte_range.start..]
                        .bytes()
                        .take_while(u8::is_ascii_digit)
                        .count();
                    (byte_range.start + digits + 1, |text, _| {
                        BlockContent::NumberedListItem(text)
                    })
                }
                (NodeValue::TaskItem(task), ListType::Bullet) => {
                    let symbol = self.byte_range_of(task.symbol_sourcepos)?.start;
                    (symbol + 2, |text, state| BlockContent::ToDo { state, text })
                }
                _ => return None,
            };
        let state = match &item.data.borrow().value {
            NodeValue::TaskItem(task) => match task.symbol {
                None => ToDoState::NotDone,
                Some('x' | 'X') => ToDoState::Done,
                Some(_) => return None,
            },
            _ => ToDoState::NotDone,
        };
        let head = self.read_container_head(byte_range.clone(), marker_end, item)?;
        let content = make_content(head.text.clone(), state);
        self.read_container(content, head, byte_range)
    }

    fn read_quote(&self, quote: Node<'_>, byte_range: Range<usize>) -> Option<ReadBlock> {
        if !self.text[byte_range.start..].starts_with('>') {
            return None;
        }
        let head = self.read_container_head(byte_range.clone(), byte_range.start + 1, quote)?;
        self.read_container(BlockContent::Quote(head.text.clone()), head, byte_range)
    }

    fn read_callout(
        &self,
        callout: Node<'_>,
        node_callout: &NodeCallout,
        byte_range: Range<usize>,
    ) -> Option<ReadBlock> {
        if node_callout.metadata.is_some() {
            return None;
        }
        let first_line_end = line_content_end(self.text, byte_range.start);
        let first_line = &self.text[byte_range.start..first_line_end];
        let after_quote_mark = first_line.strip_prefix('>')?.trim_start_matches([' ', '\t']);
        let (callout_type, after_type) = after_quote_mark.strip_prefix("[!")?.split_once(']')?;
        let is_type_correct = !callout_type.is_empty()
            && callout_type
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character));
        if !is_type_correct {
            return None;
        }
        let fold_state = match (after_type.chars().next(), node_callout.fold) {
            (Some('-'), CalloutFold::Collapsed) => Some(ToggleState::Closed),
            (Some('+'), CalloutFold::Expanded) => Some(ToggleState::Open),
            (_, CalloutFold::None) => None,
            _ => return None,
        };
        let mut child_nodes: Vec<Node<'_>> = callout.children().collect();
        let title_node = child_nodes
            .first()
            .filter(|node| matches!(node.data.borrow().value, NodeValue::CalloutTitle))
            .copied();
        let (title, block_id) = match title_node {
            Some(title_node) => {
                child_nodes.remove(0);
                let paragraph = title_node.first_child()?;
                let block_id = take_block_id(paragraph);
                let title = read_inline_text(&paragraph.children().collect::<Vec<_>>())?;
                (title, block_id)
            }
            None => {
                let after_fold = after_type.trim_start_matches(['+', '-']);
                if !after_fold.trim().is_empty() {
                    return None;
                }
                (InlineText::default(), None)
            }
        };
        let state = fold_state.unwrap_or(ToggleState::Open);
        let toggle_level = callout_type
            .strip_prefix("toggle-h")
            .and_then(|level| level.parse::<u8>().ok())
            .and_then(HeadingLevel::from_number);
        let content = match (callout_type, toggle_level) {
            ("toggle", _) => BlockContent::Toggle { state, title },
            (_, Some(level)) if callout_type.len() == "toggle-h1".len() => {
                BlockContent::ToggleHeading {
                    level,
                    state,
                    title,
                }
            }
            _ => BlockContent::Callout {
                callout_type: CalloutType::new(callout_type),
                fold_state,
                title,
            },
        };
        let head = ContainerHead {
            text: InlineText::default(),
            block_id,
            end: first_line_end.min(byte_range.end),
            child_nodes,
        };
        self.read_container(content, head, byte_range)
    }

    /// Reads the head of a list item or a quote.
    ///
    /// The text is the first paragraph only if it starts on the first line of the block. Then a
    /// quote with no text can keep a paragraph as a child block.
    fn read_container_head<'node>(
        &self,
        byte_range: Range<usize>,
        marker_end: usize,
        container: Node<'node>,
    ) -> Option<ContainerHead<'node>> {
        let mut child_nodes: Vec<Node<'node>> = container.children().collect();
        let first_line_end = line_content_end(self.text, byte_range.start).min(byte_range.end);
        let first_child_start = match child_nodes.first() {
            Some(first_child) => Some(self.byte_range(first_child)?.start),
            None => None,
        };
        let Some(first_child_start) = first_child_start.filter(|start| *start <= first_line_end)
        else {
            if marker_end > first_line_end
                || !self.text[marker_end..first_line_end].trim().is_empty()
            {
                return None;
            }
            return Some(ContainerHead {
                text: InlineText::default(),
                block_id: None,
                end: first_line_end,
                child_nodes,
            });
        };
        let paragraph = child_nodes.remove(0);
        if !matches!(paragraph.data.borrow().value, NodeValue::Paragraph)
            || !self.text[marker_end..first_child_start].trim().is_empty()
        {
            return None;
        }
        let end = self.byte_range(paragraph)?.end;
        let block_id = take_block_id(paragraph);
        let text = read_inline_text(&paragraph.children().collect::<Vec<_>>())?;
        Some(ContainerHead {
            text,
            block_id,
            end,
            child_nodes,
        })
    }

    fn read_container(
        &self,
        content: BlockContent,
        head: ContainerHead<'_>,
        byte_range: Range<usize>,
    ) -> Option<ReadBlock> {
        let child_blocks = self.read_blocks(head.child_nodes.into_iter(), BlockLevel::Nested)?;
        let child_blocks = self.add_empty_text_blocks(
            child_blocks,
            GapStart::Head(&content),
            head.end..byte_range.end,
            BlockLevel::Nested,
        )?;
        Some(ReadBlock {
            content,
            block_id: head.block_id,
            byte_range,
            child_blocks,
        })
    }

    /// Adds the empty text blocks of each gap, and examines the gaps.
    ///
    /// Returns `None` if a gap in a container has text, because the writer can drop it.
    fn add_empty_text_blocks(
        &self,
        blocks: Vec<ReadBlock>,
        first_gap: GapStart<'_>,
        area: Range<usize>,
        level: BlockLevel,
    ) -> Option<Vec<ReadBlock>> {
        let mut result: Vec<ReadBlock> = Vec::with_capacity(blocks.len());
        let mut last_block: Option<usize> = None;
        let mut gap_start = area.start;
        for block in blocks {
            if block.byte_range.start < gap_start {
                return None;
            }
            let gap = gap_start..block.byte_range.start;
            let before = last_block.map_or(first_gap, |index| GapStart::Block(&result[index].content));
            let base = base_line_endings(before, Some(&block.content));
            let empty_blocks = self.read_empty_text_blocks(gap, base, level)?;
            result.extend(empty_blocks);
            gap_start = block.byte_range.end;
            result.push(block);
            last_block = Some(result.len() - 1);
        }
        let last_gap = gap_start..area.end;
        match level {
            BlockLevel::TopLevel => {
                let before = last_block.map_or(first_gap, |index| GapStart::Block(&result[index].content));
                let base = base_line_endings(before, None);
                let empty_blocks = self.read_empty_text_blocks(last_gap, base, level)?;
                result.extend(empty_blocks);
            }
            BlockLevel::Nested => {
                if !is_blank_gap(self.text.get(last_gap)?) {
                    return None;
                }
            }
        }
        Some(result)
    }

    /// Returns one empty text block for each pair of line endings after the base in a blank gap.
    ///
    /// The range of each block is the end of a blank line, after its prefix. Then the writer can
    /// write text in its place and keep the line endings after it.
    fn read_empty_text_blocks(
        &self,
        gap: Range<usize>,
        base: usize,
        level: BlockLevel,
    ) -> Option<Vec<ReadBlock>> {
        let gap_text = self.text.get(gap.clone())?;
        if !is_blank_gap(gap_text) {
            return (level == BlockLevel::TopLevel).then(Vec::new);
        }
        let count = count_line_endings(gap_text).saturating_sub(base) / 2;
        let mut blocks = Vec::with_capacity(count);
        for index in 0..count {
            let line = offset_after_line_endings(self.text, gap.start, base + 2 * index)?;
            let position = line_content_end(self.text, line).min(gap.end);
            let empty_text = BlockContent::Text(InlineText::default());
            blocks.push(ReadBlock::new(empty_text, position..position));
        }
        Some(blocks)
    }

    fn read_table(
        &self,
        table_node: Node<'_>,
        table: &NodeTable,
        byte_range: Range<usize>,
    ) -> Option<ReadBlock> {
        let mut rows = Vec::new();
        for row in table_node.children() {
            let row_range = self.byte_range(row)?;
            let mut cells = Vec::new();
            let mut cells_end = row_range.start;
            for cell in row.children() {
                if let Some(cell_range) = self.byte_range(cell) {
                    cells_end = cells_end.max(cell_range.end);
                }
                cells.push(read_inline_text(&cell.children().collect::<Vec<_>>())?);
            }
            // `comrak` drops the cells after the last column. Thus such a row is raw.
            let after_cells = self.text.get(cells_end..row_range.end).unwrap_or("");
            if !matches!(after_cells.trim(), "" | "|") {
                return None;
            }
            rows.push(cells);
        }
        let alignments = table.alignments.iter().map(|alignment| match alignment {
            TableAlignment::None => TableColumnAlignment::NotSet,
            TableAlignment::Left => TableColumnAlignment::Left,
            TableAlignment::Center => TableColumnAlignment::Center,
            TableAlignment::Right => TableColumnAlignment::Right,
        });
        let mut rows = rows.into_iter();
        let header_cells = rows.next()?;
        let table = Table::new(header_cells, alignments.collect(), rows.collect()).ok()?;
        Some(ReadBlock::new(BlockContent::Table(table), byte_range))
    }
}

/// Reads a paragraph as an image block or a text block.
fn read_paragraph(paragraph: Node<'_>, byte_range: Range<usize>) -> Option<ReadBlock> {
    let block_id = take_block_id(paragraph);
    let inline_nodes: Vec<Node<'_>> = paragraph.children().collect();
    let content = match read_image(&inline_nodes) {
        Some(image) => image,
        None => BlockContent::Text(read_inline_text(&inline_nodes)?),
    };
    let mut block = ReadBlock::new(content, byte_range);
    block.block_id = block_id;
    Some(block)
}

/// Reads a paragraph that has only one image with a plain caption and no title.
fn read_image(inline_nodes: &[Node<'_>]) -> Option<BlockContent> {
    let [image] = inline_nodes else {
        return None;
    };
    let NodeValue::Image(link) = &image.data.borrow().value else {
        return None;
    };
    if !link.title.is_empty() {
        return None;
    }
    let mut caption = String::new();
    for caption_node in image.children() {
        match &caption_node.data.borrow().value {
            NodeValue::Text(text) => caption.push_str(text),
            _ => return None,
        }
    }
    Some(BlockContent::Image {
        caption,
        target: link.url.clone(),
    })
}

/// Removes the block ID at the end of a paragraph or a heading and returns it.
///
/// The function also removes the spaces before the block ID, because the writer writes one
/// space there.
fn take_block_id(block_node: Node<'_>) -> Option<BlockId> {
    let last_node = block_node.last_child()?;
    let block_id = match &last_node.data.borrow().value {
        NodeValue::BlockId(block_id) => BlockId::new(&block_id.name),
        _ => return None,
    };
    last_node.detach();
    if let Some(text_node) = block_node.last_child() {
        let mut node_data = text_node.data.borrow_mut();
        if let NodeValue::Text(text) = &node_data.value {
            let trimmed = text.trim_end_matches([' ', '\t']).to_owned();
            let is_empty = trimmed.is_empty();
            node_data.value = NodeValue::Text(trimmed.into());
            drop(node_data);
            if is_empty {
                text_node.detach();
            }
        }
    }
    Some(block_id)
}

/// Returns the start of the indent of indented code: 4 spaces or one tab before `code_start`.
///
/// The function stops at a character that is not a space or a tab, because that character is a
/// marker of a container.
fn find_code_indent_start(text: &str, code_start: usize) -> usize {
    let mut start = code_start;
    let mut columns = 0;
    for byte in text[..code_start].bytes().rev() {
        let width = match byte {
            b' ' => 1,
            b'\t' => 4,
            _ => break,
        };
        if columns + width > 4 {
            break;
        }
        columns += width;
        start -= 1;
    }
    start
}

/// Returns the code of a fenced code block: the literal with `\n` line endings and without its
/// last line ending.
fn read_code_text(literal: &str) -> String {
    let code = literal.replace("\r\n", "\n").replace('\r', "\n");
    match code.strip_suffix('\n') {
        Some(without_last_line_ending) => without_last_line_ending.to_owned(),
        None => code,
    }
}

/// Removes `prefix` from each line after the first line. A blank line can have the prefix without
/// its last spaces.
///
/// Returns `None` if a line does not start with the prefix.
fn remove_line_prefixes(text: &str, prefix: &str) -> Option<String> {
    let blank_prefix = layout::blank_line_prefix(prefix);
    let mut result = String::with_capacity(text.len());
    for (index, (line, line_ending)) in layout::split_lines(text).enumerate() {
        let line_without_prefix = if index == 0 {
            line
        } else if let Some(rest) = line.strip_prefix(prefix) {
            rest
        } else if line.trim_end_matches([' ', '\t']) == blank_prefix {
            ""
        } else {
            return None;
        };
        result.push_str(line_without_prefix);
        result.push_str(line_ending);
    }
    Some(result)
}
