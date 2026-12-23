//! What: This file is responsible for the styled text that Swift draws: the text of a block, the
//! styles of its parts, and the colours of its code.
//! Why: Swift counts text in UTF-16, and the core counts it in bytes. One place changes the offsets.
//! How: `RichText` has the text and its runs, in the order of the text. One pass over the text gives
//! all the offsets. The enums copy the colours, the marks, and the tokens of `mind-editor`. Each has
//! one `match` with no `_` arm from the core, and the way back looks in the list of the core.

use std::ops::Range;

use boltffi::*;
use mind_editor::{
    Block, Colour, Mark,
    code::{Token, TokenKind},
};

/// The text of a block with its styles.
#[data]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RichText {
    /// The text.
    pub text: String,
    /// The parts of the text with a style, in their order.
    pub styles: Vec<StyleRun>,
    /// The parts of the text with a code colour, in their order.
    pub code: Vec<CodeRun>,
}

/// A part of a text with one style. The offsets are in UTF-16.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRun {
    /// The first unit of the part.
    pub start: u32,
    /// The unit after the last.
    pub end: u32,
    /// The style.
    pub style: TextStyle,
}

/// The style of a part of a text.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// The marks, such as bold.
    pub marks: Vec<TextMark>,
    /// The colour of the text.
    pub colour: TextColour,
    /// The colour of the fill behind the text.
    pub highlight: TextColour,
    /// The address that a tap opens, or `nil`.
    pub link: Option<String>,
}

/// A part of a code block with one colour. The offsets are in UTF-16.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeRun {
    /// The first unit of the part.
    pub start: u32,
    /// The unit after the last.
    pub end: u32,
    /// What the part is.
    pub token: CodeToken,
}

/// A mark of a text.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextMark {
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Text with a line under it.
    Underline,
    /// Text with a line through it.
    Strikethrough,
    /// Code in the text.
    Code,
}

impl From<Mark> for TextMark {
    fn from(mark: Mark) -> Self {
        match mark {
            Mark::Bold => Self::Bold,
            Mark::Italic => Self::Italic,
            Mark::Underline => Self::Underline,
            Mark::Strikethrough => Self::Strikethrough,
            Mark::Code => Self::Code,
        }
    }
}

impl From<TextMark> for Mark {
    fn from(mark: TextMark) -> Self {
        let mut all = Self::ALL.into_iter();
        all.find(|&each| TextMark::from(each) == mark)
            .expect("each mark is in the list")
    }
}

/// A colour of a text or of a fill.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "each colour has its own name")]
pub enum TextColour {
    Default,
    Gray,
    Brown,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Red,
}

impl From<Colour> for TextColour {
    fn from(colour: Colour) -> Self {
        match colour {
            Colour::Default => Self::Default,
            Colour::Gray => Self::Gray,
            Colour::Brown => Self::Brown,
            Colour::Orange => Self::Orange,
            Colour::Yellow => Self::Yellow,
            Colour::Green => Self::Green,
            Colour::Blue => Self::Blue,
            Colour::Purple => Self::Purple,
            Colour::Pink => Self::Pink,
            Colour::Red => Self::Red,
        }
    }
}

impl From<TextColour> for Colour {
    fn from(colour: TextColour) -> Self {
        let mut all = Self::ALL.into_iter();
        all.find(|&each| TextColour::from(each) == colour)
            .expect("each colour is in the list")
    }
}

/// The name of `colour` for a person, such as "red".
#[export]
pub fn colour_name(colour: TextColour) -> String {
    Colour::from(colour).name().to_owned()
}

/// The kinds of code that have a colour of their own.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "`TokenKind` tells what each one is")]
pub enum CodeToken {
    Keyword,
    Type,
    Constant,
    Number,
    Text,
    Comment,
    Function,
    Property,
    Tag,
    Attribute,
}

impl From<TokenKind> for CodeToken {
    fn from(kind: TokenKind) -> Self {
        match kind {
            TokenKind::Keyword => Self::Keyword,
            TokenKind::Type => Self::Type,
            TokenKind::Constant => Self::Constant,
            TokenKind::Number => Self::Number,
            TokenKind::String => Self::Text,
            TokenKind::Comment => Self::Comment,
            TokenKind::Function => Self::Function,
            TokenKind::Property => Self::Property,
            TokenKind::Tag => Self::Tag,
            TokenKind::Attribute => Self::Attribute,
        }
    }
}

impl From<&mind_editor::InlineStyle> for TextStyle {
    fn from(style: &mind_editor::InlineStyle) -> Self {
        Self {
            marks: style.marks.iter().map(TextMark::from).collect(),
            colour: style.colour.into(),
            highlight: style.highlight.into(),
            link: style.link.as_deref().map(str::to_owned),
        }
    }
}

/// Changes byte ranges of `text` into UTF-16. The ranges come in the order of the text.
fn in_utf16(text: &str) -> impl FnMut(&Range<usize>) -> (u32, u32) {
    let (mut byte, mut unit) = (0, 0);
    let mut unit_at = move |at: usize| {
        unit += text[byte..at].encode_utf16().count() as u32;
        byte = at;
        unit
    };
    move |range| (unit_at(range.start), unit_at(range.end))
}

impl RichText {
    /// The text of `block` with its styles.
    pub(super) fn new(block: &Block) -> Self {
        let mut offsets = in_utf16(block.text());
        let runs = block.spans().iter().map(|span| {
            let (start, end) = offsets(&span.range);
            StyleRun {
                start,
                end,
                style: (&span.style).into(),
            }
        });
        Self {
            styles: runs.collect(),
            text: block.text().to_owned(),
            code: Vec::new(),
        }
    }
}

/// The colours of `tokens`, which are the tokens of `text`.
pub(super) fn code_runs(text: &str, tokens: &[Token]) -> Vec<CodeRun> {
    let mut offsets = in_utf16(text);
    let run = |token: &Token| {
        let (start, end) = offsets(&token.range);
        CodeRun {
            start,
            end,
            token: token.kind.into(),
        }
    };
    tokens.iter().map(run).collect()
}
