//! What: This file is responsible for the style of a piece of text. A style has marks, a text
//! colour, a highlight, and a link.
//! Why: the text of a block stays plain, thus the search and the word count read it as is. The
//! styles go next to it, as a list of styled ranges.
//! How: `InlineStyle` is the style of one character. `Spans` keeps the ranges of a block that
//! have a style other than the default. `mark` and `colour` hold the lists of the marks and of
//! the colours, and `link` holds the rules of a link address.

mod colour;
pub mod link;
mod mark;
mod spans;

use std::sync::Arc;

pub use colour::Colour;
pub use mark::{Mark, Marks};
pub use spans::{Span, Spans};

/// The style of a piece of text. The default is plain text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct InlineStyle {
    /// The marks, such as bold.
    pub marks: Marks,
    /// The colour of the text.
    pub colour: Colour,
    /// The colour of the fill behind the text.
    pub highlight: Colour,
    /// The address that a click opens, or `None`. The copies of a link share one text.
    pub link: Option<Arc<str>>,
}

impl InlineStyle {
    /// True for plain text: no mark, no colour, and no link.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// The style of text typed after a character with this style: the same style, but not the
    /// link, as in Notion. Thus text typed after a link is not part of it.
    pub fn typed(&self) -> Self {
        Self {
            link: None,
            ..self.clone()
        }
    }
}
