//! The Markdown form of one block without its child blocks, in the forms of tech plan section 2.

use crate::contract::blocks::{BlockContent, BlockId, ToDoState, ToggleState};
use crate::contract::inlines::InlineText;
use crate::contract::tables::{Table, TableColumnAlignment};
use crate::markdown::inline_writer::{InlineTextPlace, write_inline_markdown};
use crate::markdown::layout;

/// The line ending of the page and the prefix of each later line of a block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BlockLines<'a> {
    pub(crate) line_ending: &'a str,
    pub(crate) prefix: &'a str,
}

/// The line endings that a text keeps when the writer puts it in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineEndingForm {
    /// Each line ending becomes the line ending of the page. This is for new Markdown.
    Page,
    /// Each line ending stays as it is. A raw block keeps its exact bytes with this form.
    Kept,
}

impl BlockLines<'_> {
    /// Joins the lines of `text` and puts the prefix before each later line. A blank line gets
    /// the prefix without its last spaces.
    fn join_lines(&self, text: &str, form: LineEndingForm) -> String {
        let blank_prefix = layout::blank_line_prefix(self.prefix);
        let mut result = String::with_capacity(text.len());
        for (index, (line, line_ending)) in layout::split_lines(text).enumerate() {
            if index > 0 {
                result.push_str(if line.is_empty() {
                    blank_prefix
                } else {
                    self.prefix
                });
            }
            result.push_str(line);
            match form {
                LineEndingForm::Kept => result.push_str(line_ending),
                LineEndingForm::Page if !line_ending.is_empty() => {
                    result.push_str(self.line_ending);
                }
                LineEndingForm::Page => {}
            }
        }
        result
    }
}

/// Writes a block without its child blocks.
///
/// For a block with child blocks, this is the head: the first line, or the marker and the first
/// paragraph. `list_number` is the number of a numbered list item.
pub(crate) fn write_block_content(
    content: &BlockContent,
    block_id: Option<&BlockId>,
    list_number: usize,
    lines: &BlockLines<'_>,
) -> String {
    match content {
        BlockContent::Text(text) => write_paragraph_text(text, block_id, lines),
        BlockContent::Heading { level, text } => {
            let marker = "#".repeat(usize::from(level.number()));
            join_marker_and_text(&marker, write_single_line_text(text, block_id))
        }
        BlockContent::BulletedListItem(text) | BlockContent::NumberedListItem(text) => {
            let marker = list_marker(content, list_number);
            write_marker_and_paragraph(&marker, text, block_id, lines)
        }
        BlockContent::ToDo { state, text } => {
            let marker = match state {
                ToDoState::NotDone => "- [ ]",
                ToDoState::Done => "- [x]",
            };
            write_marker_and_paragraph(marker, text, block_id, lines)
        }
        BlockContent::Quote(text) => write_marker_and_paragraph(">", text, block_id, lines),
        BlockContent::Toggle { .. }
        | BlockContent::ToggleHeading { .. }
        | BlockContent::Callout { .. } => write_callout_line(content, block_id),
        BlockContent::Divider => String::from("---"),
        BlockContent::Code {
            language_name,
            code,
        } => write_code(language_name, code, lines),
        BlockContent::Image { caption, target } => {
            let caption = write_inline_markdown(
                &InlineText::from_plain_text(caption),
                InlineTextPlace::SingleLine,
            );
            let image = format!("![{caption}]({})", write_link_target(target));
            image + &write_block_id(block_id)
        }
        BlockContent::Table(table) => write_table(table, lines),
        BlockContent::RawMarkdown(raw_text) => lines.join_lines(raw_text, LineEndingForm::Kept),
    }
}

/// Returns `true` if a block of this content cannot hold a block ID on its own line.
///
/// The writer puts the block ID of such a block in its own paragraph after it.
pub(crate) fn has_no_block_id_form(content: &BlockContent) -> bool {
    matches!(
        content,
        BlockContent::Divider
            | BlockContent::Code { .. }
            | BlockContent::Table(_)
            | BlockContent::RawMarkdown(_)
    )
}

/// Writes the block ID of a divider, a code block, a table, or a raw block as a paragraph.
pub(crate) fn write_block_id_paragraph(block_id: &BlockId) -> Option<String> {
    is_block_id_correct(block_id).then(|| format!("^{}", block_id.as_str()))
}

/// Returns the indent of the child blocks of a block, after the prefix of the block.
pub(crate) fn write_child_indent(content: &BlockContent, list_number: usize) -> String {
    match content {
        BlockContent::NumberedListItem(_) => " ".repeat(list_marker(content, list_number).len() + 1),
        BlockContent::Quote(_)
        | BlockContent::Toggle { .. }
        | BlockContent::ToggleHeading { .. }
        | BlockContent::Callout { .. } => String::from("> "),
        _ => String::from("  "),
    }
}

/// Writes the first line of a toggle, a toggle heading, or a callout.
pub(crate) fn write_callout_line(content: &BlockContent, block_id: Option<&BlockId>) -> String {
    let (callout_type, fold_state, title) = match content {
        BlockContent::Toggle { state, title } => (String::from("toggle"), Some(*state), title),
        BlockContent::ToggleHeading {
            level,
            state,
            title,
        } => (format!("toggle-h{}", level.number()), Some(*state), title),
        BlockContent::Callout {
            callout_type,
            fold_state,
            title,
        } => (write_callout_type(callout_type.as_str()), *fold_state, title),
        _ => return String::new(),
    };
    let fold_sign = match fold_state {
        None => "",
        Some(ToggleState::Closed) => "-",
        Some(ToggleState::Open) => "+",
    };
    let head = format!("> [!{callout_type}]{fold_sign}");
    join_marker_and_text(&head, write_single_line_text(title, block_id))
}

/// Writes the text of a paragraph and its block ID, with the prefix on each later line.
pub(crate) fn write_paragraph_text(
    text: &InlineText,
    block_id: Option<&BlockId>,
    lines: &BlockLines<'_>,
) -> String {
    if text.text().is_empty() {
        return String::new();
    }
    let markdown = write_inline_markdown(text, InlineTextPlace::Paragraph);
    lines.join_lines(&markdown, LineEndingForm::Page) + &write_block_id(block_id)
}

/// Returns ` ^id` for a block ID that Markdown can hold, and an empty text for each other ID.
fn write_block_id(block_id: Option<&BlockId>) -> String {
    match block_id {
        Some(block_id) if is_block_id_correct(block_id) => format!(" ^{}", block_id.as_str()),
        _ => String::new(),
    }
}

/// Returns `true` if `comrak` reads the block ID back. It reads only letters, digits, and `-`.
fn is_block_id_correct(block_id: &BlockId) -> bool {
    let id = block_id.as_str();
    !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

/// Writes a text on one line with its block ID. A text with no text gets no block ID, because
/// `comrak` reads `# ^id` as the text `^id`.
fn write_single_line_text(text: &InlineText, block_id: Option<&BlockId>) -> String {
    if text.text().is_empty() {
        return String::new();
    }
    write_inline_markdown(text, InlineTextPlace::SingleLine) + &write_block_id(block_id)
}

fn join_marker_and_text(marker: &str, text: String) -> String {
    if text.is_empty() {
        marker.to_owned()
    } else {
        format!("{marker} {text}")
    }
}

/// Writes a list item or a quote. Later lines of the paragraph get the indent of the marker.
fn write_marker_and_paragraph(
    marker: &str,
    text: &InlineText,
    block_id: Option<&BlockId>,
    lines: &BlockLines<'_>,
) -> String {
    let indent = if marker == ">" {
        String::from("> ")
    } else {
        " ".repeat(marker.find('[').unwrap_or(marker.len() + 1))
    };
    let prefix = format!("{}{indent}", lines.prefix);
    let paragraph_lines = BlockLines {
        line_ending: lines.line_ending,
        prefix: &prefix,
    };
    join_marker_and_text(
        marker,
        write_paragraph_text(text, block_id, &paragraph_lines),
    )
}

/// Returns the marker of a new list item: `-` or the number with a full stop.
fn list_marker(content: &BlockContent, list_number: usize) -> String {
    match content {
        BlockContent::NumberedListItem(_) => format!("{list_number}."),
        _ => String::from("-"),
    }
}

/// Keeps only the characters that the reader accepts in a callout type.
///
/// A callout type with no such character becomes `note`.
fn write_callout_type(callout_type: &str) -> String {
    let kept: String = callout_type
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || "-_".contains(*character))
        .collect();
    if kept.is_empty() {
        String::from("note")
    } else {
        kept
    }
}

/// Writes a fenced code block. The fence is longer than each run of fence characters in the code.
fn write_code(language_name: &str, code: &str, lines: &BlockLines<'_>) -> String {
    let fence_character = if language_name.contains('`') { '~' } else { '`' };
    let longest_run = longest_run_of(code, fence_character);
    let fence = fence_character.to_string().repeat(longest_run.max(2) + 1);
    let language_name = language_name.replace(['\r', '\n'], " ");
    let mut result = format!("{fence}{language_name}");
    if !code.is_empty() {
        let code = code.replace("\r\n", "\n").replace('\r', "\n");
        for line in code.split('\n') {
            result.push_str(lines.line_ending);
            result.push_str(if line.is_empty() {
                layout::blank_line_prefix(lines.prefix)
            } else {
                lines.prefix
            });
            result.push_str(line);
        }
    }
    format!("{result}{}{}{fence}", lines.line_ending, lines.prefix)
}

fn longest_run_of(text: &str, wanted: char) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for character in text.chars() {
        current = if character == wanted { current + 1 } else { 0 };
        longest = longest.max(current);
    }
    longest
}

/// Writes the target of an image. A target with a space, a parenthesis, or an escape character
/// goes in `<` and `>`, with a backslash before each character that `comrak` changes.
fn write_link_target(target: &str) -> String {
    let needs_brackets = target.chars().any(|character| {
        character.is_whitespace() || character.is_control() || "()<>\\&".contains(character)
    });
    if !needs_brackets {
        return target.to_owned();
    }
    let mut result = String::from("<");
    for character in target.chars() {
        match character {
            '\\' | '<' | '>' | '&' => {
                result.push('\\');
                result.push(character);
            }
            '\r' | '\n' => result.push(' '),
            _ => result.push(character),
        }
    }
    result.push('>');
    result
}

fn write_table(table: &Table, lines: &BlockLines<'_>) -> String {
    let write_row = |cells: &[InlineText]| {
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| write_inline_markdown(cell, InlineTextPlace::TableCell))
            .collect();
        format!("| {} |", cells.join(" | "))
    };
    let delimiters: Vec<&str> = table
        .column_alignments()
        .iter()
        .map(|alignment| match alignment {
            TableColumnAlignment::NotSet => "---",
            TableColumnAlignment::Left => ":---",
            TableColumnAlignment::Center => ":---:",
            TableColumnAlignment::Right => "---:",
        })
        .collect();
    let mut rows = vec![
        write_row(table.header_cells()),
        format!("| {} |", delimiters.join(" | ")),
    ];
    rows.extend(table.rows().iter().map(|row| write_row(row)));
    let separator = format!("{}{}", lines.line_ending, lines.prefix);
    rows.join(&separator)
}
