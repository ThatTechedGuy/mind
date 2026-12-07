//! The layout rules that the reader and the writer share: line endings, gaps, and line prefixes.
//!
//! A gap is the bytes between two blocks. The writer puts a separator in a new gap. The reader
//! reads each pair of extra blank lines in a gap as one empty text block. The two use the same
//! base count of line endings, thus an empty text block stays after a save and a read.

use crate::contract::blocks::{Block, BlockContent};

/// The thing before a gap.
#[derive(Debug, Clone, Copy)]
pub(crate) enum GapStart<'page> {
    /// The start of a page with no properties.
    PageStart,
    /// The closing `---` line of the page properties.
    Properties,
    /// The first line or the first paragraph of a block with child blocks.
    Head(&'page BlockContent),
    /// A block before the next block at the same level.
    Block(&'page BlockContent),
}

/// Returns the number of line endings that a gap needs before `next`, with no empty text block.
///
/// `next` is `None` at the end of the page.
pub(crate) fn base_line_endings(gap_start: GapStart<'_>, next: Option<&BlockContent>) -> usize {
    match gap_start {
        GapStart::PageStart => 0,
        GapStart::Properties => 1,
        GapStart::Head(parent) if head_ends_on_first_line(parent) => 1,
        // A bulleted list can interrupt a paragraph. Other blocks need a blank line.
        GapStart::Head(_)
            if matches!(
                next,
                Some(BlockContent::BulletedListItem(_) | BlockContent::ToDo { .. })
            ) =>
        {
            1
        }
        GapStart::Head(_) => 2,
        GapStart::Block(previous) => match next {
            None => 1,
            Some(next) if is_same_list(previous, next) => 1,
            Some(_) => 2,
        },
    }
}

/// Returns `true` if the head of a block is only its first line, with no paragraph below it.
///
/// A to-do with no text is not such a head: `comrak` reads `- [ ]\n  child` as the to-do `child`.
fn head_ends_on_first_line(content: &BlockContent) -> bool {
    match content {
        BlockContent::Toggle { .. }
        | BlockContent::ToggleHeading { .. }
        | BlockContent::Callout { .. } => true,
        BlockContent::BulletedListItem(text)
        | BlockContent::NumberedListItem(text)
        | BlockContent::Quote(text) => text.text().is_empty(),
        _ => false,
    }
}

/// Returns `true` if two blocks are items of one Markdown list.
///
/// A numbered item after a bulleted item needs a blank line. Without it, `2. b` after `- a` is a
/// lazy line of the paragraph `a`.
fn is_same_list(previous: &BlockContent, next: &BlockContent) -> bool {
    let is_bulleted = |content: &BlockContent| {
        matches!(
            content,
            BlockContent::BulletedListItem(_) | BlockContent::ToDo { .. }
        )
    };
    let is_numbered = |content: &BlockContent| matches!(content, BlockContent::NumberedListItem(_));
    (is_bulleted(previous) && is_bulleted(next)) || (is_numbered(previous) && is_numbered(next))
}

/// Returns `true` for a text block with no text and no child blocks.
///
/// The writer writes such a block as two blank lines, and its range is empty. A block ID on
/// such a block has no Markdown form, thus the writer does not write it.
pub(crate) fn is_empty_text_block(block: &Block) -> bool {
    matches!(block.content(), BlockContent::Text(text) if text.text().is_empty())
        && block.child_blocks().is_empty()
}

/// Returns `true` if a gap has only blank lines, the line prefixes of a quote, and indents.
pub(crate) fn is_blank_gap(gap: &str) -> bool {
    gap.bytes()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'>' | b'\r' | b'\n'))
}

/// Returns the number of line endings in a text. A line ending is `\r\n`, `\n`, or `\r`.
pub(crate) fn count_line_endings(text: &str) -> usize {
    text.match_indices(['\r', '\n'])
        .filter(|(position, character)| {
            *character == "\r" || position == &0 || text.as_bytes()[position - 1] != b'\r'
        })
        .count()
}

/// Returns the offset after `count` line endings from `start`, or `None` if the text has fewer.
pub(crate) fn offset_after_line_endings(text: &str, start: usize, count: usize) -> Option<usize> {
    let mut offset = start;
    for _ in 0..count {
        let line_ending = text[offset..].find(['\r', '\n'])? + offset;
        offset = line_ending + 1;
        if text[line_ending..].starts_with("\r\n") {
            offset += 1;
        }
    }
    Some(offset)
}

/// Returns each line of a text with its line ending. The last line can have no line ending.
pub(crate) fn split_lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let content_end = line_content_end(rest, 0);
        let ending_length = match rest[content_end..].as_bytes() {
            [b'\r', b'\n', ..] => 2,
            [] => 0,
            _ => 1,
        };
        let (line, after_line) = rest.split_at(content_end);
        let (line_ending, next_rest) = after_line.split_at(ending_length);
        rest = next_rest;
        Some((line, line_ending))
    })
}

/// Returns the offset of the first byte of the line that contains `offset`.
pub(crate) fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind(['\r', '\n']).map_or(0, |position| position + 1)
}

/// Returns the offset of the line ending of the line that contains `offset`, or the text length.
pub(crate) fn line_content_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find(['\r', '\n'])
        .map_or(text.len(), |position| offset + position)
}

/// Returns the prefix that the later lines of a block need: the bytes before the block on its
/// first line, with each list marker and each other character changed to a space.
pub(crate) fn continuation_prefix(text: &str, block_start: usize) -> String {
    // The byte order mark is not on the screen, thus the later lines get no space for it.
    text[line_start(text, block_start)..block_start]
        .chars()
        .filter(|character| *character != '\u{feff}')
        .map(|character| match character {
            '>' | '\t' => character,
            _ => ' ',
        })
        .collect()
}

/// Returns the prefix of a blank line: the prefix without the spaces and tabs at its end.
pub(crate) fn blank_line_prefix(prefix: &str) -> &str {
    prefix.trim_end_matches([' ', '\t'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_endings_count_a_lone_carriage_return_and_crlf_as_one() {
        assert_eq!(count_line_endings("a\r\nb\rc\n\n"), 4);
        assert_eq!(offset_after_line_endings("a\r\nb\rc", 0, 2), Some(5));
        assert_eq!(offset_after_line_endings("a\n", 0, 2), None);
    }

    #[test]
    fn continuation_prefix_keeps_quote_marks_and_changes_markers_to_spaces() {
        let text = "x\n> 1. - item";
        assert_eq!(continuation_prefix(text, text.len() - 4), ">      ");
        assert_eq!(blank_line_prefix(">      "), ">");
    }
}
