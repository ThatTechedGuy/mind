//! The text of a block and its inline marks (PRD E5).

use std::error::Error;
use std::fmt;
use std::ops::Range;

use crate::contract::content_colours::ContentColour;

/// The target of a `[[...]]` link, as the page file gives it.
///
/// The target is a page title or a vault path without `.md`. It can have a `#heading` part.
/// The links module finds the page of a target.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageLinkTarget(String);

impl PageLinkTarget {
    /// Makes a link target from the text between `[[` and `]]`, without a `|label` part.
    pub fn new(target: &str) -> Self {
        Self(target.to_owned())
    }

    /// Returns the target as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An inline mark on a range of text.
///
/// Tech plan section 2 gives the form of each mark in a page file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InlineMark {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Text with a line below it.
    Underline,
    /// Inline code.
    Code,
    /// Text with a line through it.
    Strikethrough,
    /// A link to a web address: `[text](url)`.
    Link {
        /// The address in the parentheses.
        url: String,
    },
    /// A link to a page: `[[target]]` or `[[target|text]]`.
    PageLink {
        /// The page that the link points to.
        target: PageLinkTarget,
    },
    /// Text in a content colour.
    TextColour(ContentColour),
    /// Text with a highlight behind it.
    Highlight {
        /// The colour of the highlight. `None` is the form `==text==`, which names no colour.
        colour: Option<ContentColour>,
    },
}

impl InlineMark {
    /// Returns the kind of the mark, without its values.
    pub fn kind(&self) -> InlineMarkKind {
        match self {
            Self::Bold => InlineMarkKind::Bold,
            Self::Italic => InlineMarkKind::Italic,
            Self::Underline => InlineMarkKind::Underline,
            Self::Code => InlineMarkKind::Code,
            Self::Strikethrough => InlineMarkKind::Strikethrough,
            Self::Link { .. } => InlineMarkKind::Link,
            Self::PageLink { .. } => InlineMarkKind::PageLink,
            Self::TextColour(_) => InlineMarkKind::TextColour,
            Self::Highlight { .. } => InlineMarkKind::Highlight,
        }
    }
}

/// The kind of an inline mark, without its values.
///
/// The format toolbar uses the kind to show and to remove a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InlineMarkKind {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Text with a line below it.
    Underline,
    /// Inline code.
    Code,
    /// Text with a line through it.
    Strikethrough,
    /// A link to a web address.
    Link,
    /// A link to a page.
    PageLink,
    /// Text in a content colour.
    TextColour,
    /// Text with a highlight behind it.
    Highlight,
}

/// One inline mark and the range of text that has it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InlineMarkRange {
    byte_range: Range<usize>,
    mark: InlineMark,
}

impl InlineMarkRange {
    /// Makes a mark on the bytes `byte_range` of a text.
    ///
    /// [`InlineText::new`] makes sure that the range is in its text.
    pub fn new(byte_range: Range<usize>, mark: InlineMark) -> Self {
        Self { byte_range, mark }
    }

    /// Returns the range of the mark, in UTF-8 bytes of the text.
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }

    /// Returns the mark.
    pub fn mark(&self) -> &InlineMark {
        &self.mark
    }
}

/// The text of a block with its inline marks.
///
/// The text has no Markdown syntax. Two marks can be on the same bytes.
/// Each mark range is not empty, and it starts and ends between two characters of the text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct InlineText {
    text: String,
    mark_ranges: Vec<InlineMarkRange>,
}

impl InlineText {
    /// Makes a text with marks.
    ///
    /// # Errors
    ///
    /// Returns an error if a mark range is empty, is not in the text, or divides a character.
    pub fn new(
        text: String,
        mark_ranges: Vec<InlineMarkRange>,
    ) -> Result<Self, InvalidInlineMarkRange> {
        for mark_range in &mark_ranges {
            let Range { start, end } = mark_range.byte_range();
            let is_in_text = start < end && end <= text.len();
            if !is_in_text || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                return Err(InvalidInlineMarkRange {
                    byte_range: start..end,
                    text_length: text.len(),
                });
            }
        }
        Ok(Self { text, mark_ranges })
    }

    /// Makes a text with no marks.
    pub fn from_plain_text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            mark_ranges: Vec::new(),
        }
    }

    /// Returns the text without the marks.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the marks, in the order that the maker of the text gave.
    pub fn mark_ranges(&self) -> &[InlineMarkRange] {
        &self.mark_ranges
    }

    /// Returns the text and the marks as two values.
    ///
    /// An operation changes the two values and then makes a new text with [`InlineText::new`].
    pub fn into_text_and_mark_ranges(self) -> (String, Vec<InlineMarkRange>) {
        (self.text, self.mark_ranges)
    }
}

/// The error for a mark range that is not a range of characters in its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInlineMarkRange {
    byte_range: Range<usize>,
    text_length: usize,
}

impl InvalidInlineMarkRange {
    /// Returns the range that is not correct.
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }

    /// Returns the length of the text, in bytes.
    pub fn text_length(&self) -> usize {
        self.text_length
    }
}

impl fmt::Display for InvalidInlineMarkRange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the mark range {}..{} is not a range of characters in a text of {} bytes",
            self.byte_range.start, self.byte_range.end, self.text_length
        )
    }
}

impl Error for InvalidInlineMarkRange {}

#[cfg(test)]
mod tests {
    use super::*;

    fn bold(byte_range: Range<usize>) -> InlineMarkRange {
        InlineMarkRange::new(byte_range, InlineMark::Bold)
    }

    #[test]
    fn text_accepts_marks_on_ranges_of_characters() {
        // `é` has 2 bytes. Thus the text has 5 bytes.
        let text = InlineText::new(String::from("café"), vec![bold(0..5), bold(3..5)]).unwrap();
        assert_eq!(text.text(), "café");
        assert_eq!(text.mark_ranges().len(), 2);
        assert_eq!(text.mark_ranges()[1].byte_range(), 3..5);
    }

    #[test]
    fn text_refuses_a_range_after_its_end() {
        let error = InlineText::new(String::from("café"), vec![bold(2..6)]).unwrap_err();
        assert_eq!(error.byte_range(), 2..6);
        assert_eq!(error.text_length(), 5);
        assert_eq!(
            error.to_string(),
            "the mark range 2..6 is not a range of characters in a text of 5 bytes"
        );
    }

    #[test]
    fn text_refuses_a_range_that_divides_a_character() {
        assert!(InlineText::new(String::from("café"), vec![bold(0..4)]).is_err());
        assert!(InlineText::new(String::from("éa"), vec![bold(1..3)]).is_err());
    }

    #[test]
    fn text_refuses_an_empty_range() {
        assert!(InlineText::new(String::from("abc"), vec![bold(1..1)]).is_err());
        assert!(InlineText::new(String::new(), vec![bold(0..0)]).is_err());
    }

    #[test]
    fn plain_text_has_no_marks_and_gives_its_two_values_back() {
        let text = InlineText::from_plain_text("abc");
        assert!(text.mark_ranges().is_empty());
        assert_eq!(
            text.into_text_and_mark_ranges(),
            (String::from("abc"), Vec::new())
        );
    }

    #[test]
    fn each_mark_gives_its_kind() {
        let link = InlineMark::Link {
            url: String::from("https://example.com"),
        };
        assert_eq!(link.kind(), InlineMarkKind::Link);
        let highlight = InlineMark::Highlight { colour: None };
        assert_eq!(highlight.kind(), InlineMarkKind::Highlight);
        let page_link = InlineMark::PageLink {
            target: PageLinkTarget::new("Projects/Mind"),
        };
        assert_eq!(page_link.kind(), InlineMarkKind::PageLink);
    }
}
