//! What: This file is responsible for the styled ranges of the text of one block. It also moves
//! them when an edit changes the text.
//! Why: each edit, undo, and save must keep the styles on the same characters. Only these
//! methods change a list, thus each list stays in one form.
//! How: a sorted list of byte ranges, each with a style that is not plain. Two ranges never
//! overlap, a range is never empty, and two ranges that touch have different styles. Thus two
//! lists are equal when each character has the same style, and each op keeps its exact
//! inverse. An edit makes the new list in one pass over the old one. An empty list does not
//! allocate.

use std::ops::Range;

use super::InlineStyle;

/// One styled range of text: UTF-8 byte offsets in the text of the block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Span {
    /// The bytes of the text that have the style.
    pub range: Range<usize>,
    /// The style. It is not plain.
    pub style: InlineStyle,
}

/// The styled ranges of the text of one block, in the order of the text. The text that no
/// range covers is plain.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Spans(Vec<Span>);

impl Spans {
    /// `len` bytes of text, all with `style`.
    pub fn whole(len: usize, style: InlineStyle) -> Self {
        let mut spans = Self::default();
        spans.push(0..len, style);
        spans
    }

    /// The list of `spans`, or `None` when a span comes before the end of the span before it.
    /// Empty spans and plain spans go, and two spans that touch with the same style become one.
    pub fn from_spans(spans: impl IntoIterator<Item = Span>) -> Option<Self> {
        let mut list = Self::default();
        let mut end = 0;
        for Span { range, style } in spans {
            if range.start < end || range.end < range.start {
                return None;
            }
            end = range.end;
            list.push(range, style);
        }
        Some(list)
    }

    /// True when all of the text is plain.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The spans, in the order of the text.
    pub fn iter(&self) -> std::slice::Iter<'_, Span> {
        self.0.iter()
    }

    /// The style of the character that ends at byte `at`. Plain at the start of the text.
    pub fn style_before(&self, at: usize) -> InlineStyle {
        let index = self.0.partition_point(|span| span.range.end < at);
        self.0
            .get(index)
            .filter(|span| span.range.start < at)
            .map_or_else(InlineStyle::default, |span| span.style.clone())
    }

    /// The spans of the bytes in `range`, with offsets from the start of `range`.
    pub fn slice(&self, range: Range<usize>) -> Self {
        let mut slice = Self::default();
        for span in &self.0 {
            if span.range.end > range.start && span.range.start < range.end {
                let start = span.range.start.max(range.start) - range.start;
                let end = span.range.end.min(range.end) - range.start;
                slice.push(start..end, span.style.clone());
            }
        }
        slice
    }

    /// Moves the spans for `len` new bytes at `at`, which have the spans `new`. A span of `new`
    /// ends at `len` at the latest, thus no span is ever past the end of the text.
    pub(crate) fn insert(&mut self, at: usize, len: usize, new: &Spans) {
        if self.is_empty() && new.is_empty() {
            return;
        }
        let mut list = Self::default();
        for span in self.0.iter().filter(|span| span.range.start < at) {
            list.push(span.range.start..span.range.end.min(at), span.style.clone());
        }
        list.append(at, new, len);
        for span in self.0.iter().filter(|span| span.range.end > at) {
            let start = span.range.start.max(at) + len;
            list.push(start..span.range.end + len, span.style.clone());
        }
        *self = list;
    }

    /// Moves the spans for the removal of the bytes in `range`.
    pub(crate) fn remove(&mut self, range: Range<usize>) {
        if self.is_empty() {
            return;
        }
        let len = range.len();
        let mut list = Self::default();
        for span in self.0.iter().filter(|span| span.range.start < range.start) {
            let end = span.range.end.min(range.start);
            list.push(span.range.start..end, span.style.clone());
        }
        for span in self.0.iter().filter(|span| span.range.end > range.end) {
            let start = span.range.start.max(range.end) - len;
            list.push(start..span.range.end - len, span.style.clone());
        }
        *self = list;
    }

    /// Cuts the list at byte `at`: the spans before `at` stay, and the spans after it come
    /// back, with offsets from `at`.
    pub(crate) fn split_off(&mut self, at: usize) -> Self {
        let after = self.slice(at..usize::MAX);
        self.remove(at..usize::MAX);
        after
    }

    /// Adds the first `len` bytes of the spans of `other`, which start at byte `at`, after the
    /// spans of the list. The list ends at `at` at the latest, and a span of `other` ends at
    /// `len` at the latest, thus no span is ever past the end of the text.
    pub(crate) fn append(&mut self, at: usize, other: &Spans, len: usize) {
        while let Some(last) = self.0.last_mut() {
            if last.range.start < at {
                last.range.end = last.range.end.min(at);
                break;
            }
            self.0.pop();
        }
        for span in other.0.iter().take_while(|span| span.range.start < len) {
            let range = span.range.start + at..span.range.end.min(len) + at;
            self.push(range, span.style.clone());
        }
    }

    /// Gives each byte in `range` the style that `change` makes from its style, also each
    /// plain byte. The bytes out of `range` keep their styles.
    pub(crate) fn restyle(
        &mut self,
        range: Range<usize>,
        change: impl Fn(&InlineStyle) -> InlineStyle,
    ) {
        let mut list = Self::default();
        // Cuts a piece of the text at the ends of `range`, and changes the part inside it.
        let piece = |list: &mut Self, piece: Range<usize>, style: &InlineStyle| {
            let start = range.start.clamp(piece.start, piece.end);
            let end = range.end.clamp(start, piece.end);
            list.push(piece.start..start, style.clone());
            list.push(start..end, change(style));
            list.push(end..piece.end, style.clone());
        };
        let plain = InlineStyle::default();
        let mut end = 0;
        for span in &self.0 {
            piece(&mut list, end..span.range.start, &plain);
            piece(&mut list, span.range.clone(), &span.style);
            end = span.range.end;
        }
        piece(&mut list, end..end.max(range.end), &plain);
        *self = list;
    }

    /// Adds a span after the last span, and keeps the form of the list.
    fn push(&mut self, range: Range<usize>, style: InlineStyle) {
        if range.is_empty() || style.is_plain() {
            return;
        }
        match self.0.last_mut() {
            Some(last) if last.range.end == range.start && last.style == style => {
                last.range.end = range.end;
            }
            last => {
                debug_assert!(last.is_none_or(|last| last.range.end <= range.start));
                self.0.push(Span { range, style });
            }
        }
    }
}
