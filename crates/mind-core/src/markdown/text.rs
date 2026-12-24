//! What: This file is responsible for the form of a text that Markdown can hold. In this form a
//! text has no space at its ends and no space next to a line break.
//! Why: Markdown removes these spaces. The writer and the reader must remove the same ones, or the
//! Markdown of a note would change each time that Mind reads it and writes it again.
//! How: `Styled` gets a text in pieces, each with one style. It skips the spaces that Markdown
//! removes, and keeps the styles on the characters that stay.

use mind_editor::{InlineStyle, Span, Spans};

/// True for a space that Markdown can remove. A line break is not one of them.
pub(super) fn is_space(letter: char) -> bool {
    matches!(letter, ' ' | '\t' | '\r' | '\x0b' | '\x0c')
}

/// A styled text that grows at its end.
#[derive(Default)]
pub(super) struct Styled {
    text: String,
    spans: Vec<Span>,
}

impl Styled {
    /// Adds `text`, all of it with `style`.
    pub(super) fn push(&mut self, text: &str, style: &InlineStyle) {
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                self.trim();
                if !self.text.is_empty() {
                    self.add("\n", style);
                }
            }
            let at_start = self.text.is_empty() || self.text.ends_with('\n');
            let line = match at_start {
                true => line.trim_start_matches(is_space),
                false => line,
            };
            // A carriage return ends a line in Markdown, also in the middle of a text.
            for (index, part) in line.split('\r').enumerate() {
                if index > 0 {
                    self.add(" ", style);
                }
                self.add(part, style);
            }
        }
    }

    /// The text and its styles, with no space and no line break at the ends.
    pub(super) fn finish(mut self) -> (String, Spans) {
        let end = self
            .text
            .trim_end_matches(|c| c == '\n' || is_space(c))
            .len();
        self.cut(end);
        // Each span starts at the end of the span before it, or after it.
        let spans = Spans::from_spans(self.spans).unwrap_or_default();
        (self.text, spans)
    }

    /// Adds `text` as it is.
    fn add(&mut self, text: &str, style: &InlineStyle) {
        let start = self.text.len();
        self.text.push_str(text);
        if !text.is_empty() && !style.is_plain() {
            self.spans.push(Span {
                range: start..self.text.len(),
                style: style.clone(),
            });
        }
    }

    /// Removes the spaces at the end.
    fn trim(&mut self) {
        self.cut(self.text.trim_end_matches(is_space).len());
    }

    /// Removes the text after byte `end`.
    fn cut(&mut self, end: usize) {
        self.text.truncate(end);
        while self
            .spans
            .last()
            .is_some_and(|last| last.range.start >= end)
        {
            self.spans.pop();
        }
        if let Some(last) = self.spans.last_mut() {
            last.range.end = last.range.end.min(end);
        }
    }
}
