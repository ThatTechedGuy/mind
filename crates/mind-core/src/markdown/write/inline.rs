//! What: This file is responsible for the Markdown of the text of one block, with its styles.
//! Why: the reader must get the same text and the same styles back, and a person must be able to
//! read the Markdown. Thus Mind escapes a character only where Markdown would take it as a sign.
//! How: the styles cut the text into parts. A list of open marks goes from part to part: a mark
//! that ends closes, with the marks inside it, and a new mark opens. The mark that goes on for
//! longest opens first, and a link stays whole. Bold, italic, and strikethrough use the signs of
//! Markdown only where the characters around them make the signs work, and else the tags `<b>`,
//! `<i>`, and `<s>`. Code is always the innermost mark. `escape` writes the characters.

use std::ops::Range;
use std::sync::Arc;

use mind_editor::{Colour, InlineStyle, Mark, Spans};

use super::super::text::Styled;

/// The place of a text. It sets which characters need an escape, and how a line break looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A paragraph, also as the text of an item, a quote, or a callout.
    Paragraph,
    /// A heading, which has one line.
    Heading,
    /// A cell of a table, which has one line and ends at `|`.
    Cell,
}

/// A style that goes around a text. Inline code is not one of them, because it is always the
/// innermost one.
#[derive(Clone, PartialEq, Eq)]
enum Wrap {
    Link(Arc<str>),
    Colour(Colour),
    Highlight(Colour),
    Mark(Mark),
}

/// A wrap that is open.
struct Open {
    wrap: Wrap,
    /// The index of the part before which it closes.
    end: usize,
    /// The text that closes it.
    close: String,
}

/// The Markdown of `text` with the styles `spans`. An empty text gives an empty text.
pub(super) fn inline(text: &str, spans: &Spans, place: Place) -> String {
    let mut styled = Styled::default();
    let mut end = 0;
    for span in spans.iter() {
        styled.push(&text[end..span.range.start], &InlineStyle::default());
        styled.push(&text[span.range.clone()], &span.style);
        end = span.range.end;
    }
    styled.push(&text[end..], &InlineStyle::default());
    let (text, spans) = styled.finish();
    let mut writer = Inline::new(&text, &spans, place);
    for index in 0..writer.parts.len() {
        writer.part(index);
    }
    writer.close(0);
    let mut out = writer.out;
    if place == Place::Heading && out.ends_with('#') {
        // Markdown removes the signs at the end of a heading.
        out.insert(out.len() - 1, '\\');
    }
    out
}

/// A part of the text with one style.
struct Part {
    range: Range<usize>,
    style: InlineStyle,
    wraps: Vec<Wrap>,
}

struct Inline<'a> {
    text: &'a str,
    parts: Vec<Part>,
    place: Place,
    /// True when a part has strikethrough.
    strike: bool,
    open: Vec<Open>,
    out: String,
}

impl<'a> Inline<'a> {
    fn new(text: &'a str, spans: &Spans, place: Place) -> Self {
        let mut parts = Vec::new();
        let mut part = |range: Range<usize>, style: &InlineStyle| {
            if !range.is_empty() {
                parts.push(Part {
                    range,
                    style: style.clone(),
                    wraps: wraps(style),
                });
            }
        };
        let mut end = 0;
        for span in spans.iter() {
            part(end..span.range.start, &InlineStyle::default());
            part(span.range.clone(), &span.style);
            end = span.range.end;
        }
        part(end..text.len(), &InlineStyle::default());
        let strike = |part: &Part| part.style.marks.contains(Mark::Strikethrough);
        Self {
            text,
            strike: parts.iter().any(strike),
            parts,
            place,
            open: Vec::new(),
            out: String::with_capacity(text.len() + 8),
        }
    }

    /// Writes part `index`, after the wraps that end or start at it.
    fn part(&mut self, index: usize) {
        let ended = self.open.iter().position(|open| open.end <= index);
        self.close(ended.unwrap_or(self.open.len()));
        let mut new: Vec<(Wrap, usize)> = self.parts[index]
            .wraps
            .iter()
            .filter(|wrap| self.open.iter().all(|open| open.wrap != **wrap))
            .map(|wrap| (wrap.clone(), self.run_end(wrap, index)))
            .collect();
        // The sort is stable: of two wraps with the same end, the first of `wraps` is outside.
        new.sort_by_key(|(_, end)| std::cmp::Reverse(*end));
        let count = new.len();
        let mut joined = false;
        for (place, (wrap, end)) in new.into_iter().enumerate() {
            let end = self.cut_end(&wrap, index, end);
            let end = self.open.last().map_or(end, |outer| end.min(outer.end));
            let sign = match self.sign(&wrap, index..end, place + 1 == count, joined) {
                Some(sign) => {
                    joined = true;
                    (sign.to_owned(), sign.to_owned())
                }
                None => {
                    joined = false;
                    tags(&wrap)
                }
            };
            self.out.push_str(&sign.0);
            let close = sign.1;
            self.open.push(Open { wrap, end, close });
        }
        let part = &self.parts[index];
        let text = &self.text[part.range.clone()];
        match part.style.marks.contains(Mark::Code) {
            true => self.code(index, text),
            false => self.escape(index, text),
        }
    }

    /// Closes the open wraps from `keep` on, the innermost first.
    fn close(&mut self, keep: usize) {
        for open in self.open.drain(keep..).rev() {
            self.out.push_str(&open.close);
        }
    }

    /// The index of the first part after `index` that does not have `wrap`.
    fn run_end(&self, wrap: &Wrap, index: usize) -> usize {
        let after = &self.parts[index..];
        index
            + after
                .iter()
                .take_while(|part| part.wraps.contains(wrap))
                .count()
    }

    /// The end of `wrap`, which starts at part `index` and ends at `end`. It closes earlier where
    /// a link starts that goes on after it, thus the link stays one link.
    fn cut_end(&self, wrap: &Wrap, index: usize, end: usize) -> usize {
        if matches!(wrap, Wrap::Link(_)) {
            return end;
        }
        let link = |at: usize| self.parts[at].style.link.as_ref();
        (index + 1..end)
            .find(|&at| {
                link(at).is_some_and(|address| {
                    link(at - 1) != Some(address)
                        && self.run_end(&Wrap::Link(address.clone()), at) > end
                })
            })
            .unwrap_or(end)
    }

    /// The sign of Markdown for `wrap` around `parts`, or `None` when it needs a tag: a sign works
    /// only next to some characters. `innermost` is true when no other wrap opens after it, and
    /// `joined` when a sign opened just before it.
    fn sign(
        &self,
        wrap: &Wrap,
        parts: Range<usize>,
        innermost: bool,
        joined: bool,
    ) -> Option<&'static str> {
        let sign = match wrap {
            Wrap::Mark(Mark::Bold) => "**",
            Wrap::Mark(Mark::Italic) => "*",
            Wrap::Mark(Mark::Strikethrough) => "~~",
            _ => return None,
        };
        let (first, last) = (&self.parts[parts.start], &self.parts[parts.end - 1]);
        let (start, end) = (first.range.start, last.range.end);
        let inside = &self.text[start..end];
        let before = self.text[..start].chars().next_back();
        let after = self.text[end..].chars().next();
        let bare = |part: &Part| !part.style.marks.contains(Mark::Code);
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let edge = |c: Option<char>| space(c) || c.is_some_and(|c| c.is_ascii_punctuation());
        let (head, tail) = (inside.chars().next(), inside.chars().next_back());
        // Next to a letter outside, the character inside must also be a letter, with no other
        // sign between them.
        let starts_with_letter = letter(head) && innermost && bare(first);
        let ends_with_letter =
            letter(tail) && last.wraps.len() == self.open.len() + 1 && bare(last);
        let written = self.out.chars().next_back();
        let works = !space(head)
            && !space(tail)
            && (edge(before) || starts_with_letter)
            && (edge(after) || ends_with_letter)
            && match self.out.ends_with(&sign[..1]) {
                // Two signs of the same character next to each other become one sign.
                true => joined,
                // A sign that could also be the end of a style would end the style around it.
                false => {
                    space(written)
                        || edge(written) && starts_with_letter
                        || self.open.iter().all(|open| !open.close.starts_with('*'))
                }
            };
        works.then_some(sign)
    }

    /// Writes `text`, the text of part `index`, as inline code.
    fn code(&mut self, index: usize, text: &str) {
        let cell = self.place == Place::Cell;
        // Between backticks, a text cannot have a line break, and in a cell not `\|`. In a link,
        // `]:` could end the name of a link definition.
        let definition = text.contains("]:") && self.parts[index].style.link.is_some();
        if text.contains('\n') || definition || cell && text.contains('|') && text.contains('\\') {
            self.out.push_str("<code>");
            self.escape(index, text);
            self.out.push_str("</code>");
            return;
        }
        let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(longest + 1);
        // Markdown removes one space at each end.
        let spaces =
            text.starts_with(' ') && text.ends_with(' ') && !text.trim_matches(' ').is_empty();
        let pad = match spaces || text.starts_with('`') || text.ends_with('`') {
            true => " ",
            false => "",
        };
        self.out.push_str(&fence);
        self.out.push_str(pad);
        match cell {
            true => self.out.push_str(&text.replace('|', "\\|")),
            false => self.out.push_str(text),
        }
        self.out.push_str(pad);
        self.out.push_str(&fence);
    }

    /// Writes `text`, the text of part `index`, with an escape before each character that Markdown
    /// would take as a sign.
    fn escape(&mut self, index: usize, text: &str) {
        let in_link = self.parts[index].style.link.is_some();
        // `!` before the `[` of a link would make a picture.
        let link_next = self
            .parts
            .get(index + 1)
            .is_some_and(|part| part.style.link.is_some());
        let mut before = None;
        let mut rest = text;
        while let Some(letter) = rest.chars().next() {
            let after = &rest[letter.len_utf8()..];
            let next = after.chars().next();
            let gap = |c: Option<char>| matches!(c, Some(' ' | '\t'));
            let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            if self.place == Place::Paragraph && (self.out.is_empty() || self.out.ends_with('\n')) {
                let digits = digits_of_number(rest);
                self.out.push_str(&rest[..digits]);
                if digits > 0 || starts_block(rest, self.out.is_empty()) {
                    self.out.push('\\');
                    self.out.push_str(&rest[digits..=digits]);
                    before = rest[digits..].chars().next();
                    rest = &rest[digits + 1..];
                    continue;
                }
            }
            let escaped = match letter {
                '`' => true,
                '\\' => !(word(next) || next == Some(' ')),
                '*' => !(gap(before) && gap(next)),
                '_' => !(word(before) || before == Some('_') && !self.out.ends_with("\\_")),
                '~' => self.strike || !(before.is_none_or(char::is_whitespace) && word(next)),
                '<' => next.is_some_and(|c| c.is_ascii_alphabetic() || "/!?".contains(c)),
                '&' => is_entity(after),
                '[' => in_link,
                ']' => in_link || next == Some('('),
                '!' => next.is_none() && link_next,
                '|' => self.place == Place::Cell,
                _ => false,
            };
            // The parser also removes the other spaces of Unicode at the end of a heading.
            let removed = next.is_none() && self.place == Place::Heading && letter.is_whitespace();
            match (letter, escaped) {
                _ if removed && !letter.is_ascii() => {
                    self.out.push_str(&format!("&#{};", u32::from(letter)));
                }
                // A backslash works only when text comes after the break, with no sign between.
                ('\n', _) if self.place == Place::Paragraph && next.is_some() => {
                    self.out.push_str("\\\n");
                }
                ('\n', _) => self.out.push_str("<br>"),
                (_, true) => self.out.extend(['\\', letter]),
                (_, false) => self.out.push(letter),
            }
            before = Some(letter);
            rest = after;
        }
    }
}

/// The length of the number at the start of `text` when it would start an item of a numbered list,
/// such as 1 for "1. a". 0 for all other texts.
fn digits_of_number(text: &str) -> usize {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let mut after = text[digits..].chars();
    let item = (1..10).contains(&digits)
        && matches!(after.next(), Some('.' | ')'))
        && after.next().is_none_or(char::is_whitespace);
    if item { digits } else { 0 }
}

/// True when the first character of `text`, at the start of a line, would start a block that is not
/// a paragraph, such as "# a". On a line after the `first`, some characters also change the line
/// above: they make it a heading or a table. The first line of an item does this also, when it is
/// a row such as "|---|", because "- |---|" is the second line of a table.
fn starts_block(text: &str, first: bool) -> bool {
    let gap = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let line = text.split('\n').next().unwrap_or(text);
    let row = line.chars().all(|c| "-:| \t".contains(c));
    match text.chars().next() {
        Some('#') => gap(text.trim_start_matches('#').chars().next()),
        Some('>' | '[') => true,
        Some('+') => gap(text[1..].chars().next()),
        Some('-') => !first || row || gap(text[1..].chars().next()) || text.starts_with("--"),
        Some('|' | ':') => !first || row,
        Some('=') => !first,
        _ => false,
    }
}

/// True when `text`, which comes after `&`, makes a character by its name, such as "amp;".
fn is_entity(text: &str) -> bool {
    let name = text.trim_start_matches(|c: char| c == '#' || c.is_ascii_alphanumeric());
    name.len() < text.len() && name.starts_with(';')
}

/// The wraps of `style`, the outermost first.
fn wraps(style: &InlineStyle) -> Vec<Wrap> {
    let link = style.link.clone().map(Wrap::Link);
    let colour = (style.colour != Colour::Default).then_some(Wrap::Colour(style.colour));
    let highlight =
        (style.highlight != Colour::Default).then_some(Wrap::Highlight(style.highlight));
    let marks = style.marks.iter().filter(|mark| *mark != Mark::Code);
    link.into_iter()
        .chain(colour)
        .chain(highlight)
        .chain(marks.map(Wrap::Mark))
        .collect()
}

/// The texts that open and close `wrap`, with no sign of Markdown for a mark.
fn tags(wrap: &Wrap) -> (String, String) {
    let pair = |name: &str| (format!("<{name}>"), format!("</{name}>"));
    match wrap {
        Wrap::Link(address) => ("[".to_owned(), format!("]({})", destination(address))),
        Wrap::Colour(colour) => (
            format!("<span color=\"{}\">", colour.name()),
            "</span>".to_owned(),
        ),
        Wrap::Highlight(colour) => (
            format!("<mark color=\"{}\">", colour.name()),
            "</mark>".to_owned(),
        ),
        Wrap::Mark(Mark::Bold) => pair("b"),
        Wrap::Mark(Mark::Italic) => pair("i"),
        Wrap::Mark(Mark::Underline) => pair("u"),
        Wrap::Mark(Mark::Strikethrough) => pair("s"),
        Wrap::Mark(Mark::Code) => pair("code"),
    }
}

/// The Markdown of the address of a link. An address with a space or a bracket goes between `<`
/// and `>`.
fn destination(address: &str) -> String {
    let mut out = String::with_capacity(address.len());
    for (at, letter) in address.char_indices() {
        match letter {
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            '|' => out.push_str("&#124;"),
            '\\' | '<' | '>' => out.extend(['\\', letter]),
            '&' if is_entity(&address[at + 1..]) => out.push_str("\\&"),
            _ => out.push(letter),
        }
    }
    let plain = |c: char| !(c.is_whitespace() || c.is_control() || "()<>".contains(c));
    match !address.is_empty() && address.chars().all(plain) {
        true => out,
        false => format!("<{out}>"),
    }
}
