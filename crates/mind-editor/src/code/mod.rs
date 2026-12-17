//! What: This file is responsible for the colours of the text of a code block. It has the language
//! of the block, the language that the text looks like, and the kind of each word and sign, such as
//! a keyword or a string.
//! Why: the Mac app and the iPhone app must colour code in the same way. These rules have no
//! UI code, thus each app only gives each kind of token its colour.
//! How: `Language` is the list of the languages, and `rules` holds the words and signs of
//! each. `highlight` scans the text one time, from the start to the end, and gives the tokens
//! in the order of the text, with no overlap. `detect` gives the language that the text looks
//! like, from signs that only one language uses, such as `fn` and `::` for Rust.

mod detect;
mod language;
// The word lists of the languages are tables: one word on each line would make the file
// three times as long.
#[rustfmt::skip]
mod rules;
mod scan;

pub use detect::detect;
pub use language::Language;
pub use scan::highlight;

use std::ops::Range;

/// The kind of a piece of code. Each kind has its own colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// A word of the language, such as `fn` or `return`.
    Keyword,
    /// The name of a type, such as `i32` or `String`.
    Type,
    /// A word that is a value, such as `true` or `null`.
    Constant,
    /// A number, such as `42` or `0.5`.
    Number,
    /// A string or a character, with its quote marks.
    String,
    /// A comment, with its signs.
    Comment,
    /// The name of a function where the code calls or makes it: a word before `(`.
    Function,
    /// The name of a property or a key, before `:`, as in CSS, JSON, and YAML.
    Property,
    /// The name of an HTML tag, with `<` and `>`.
    Tag,
    /// The name of an attribute of an HTML tag.
    Attribute,
}

/// One coloured piece of the text of a code block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The byte range in the text. It starts and ends at character boundaries.
    pub range: Range<usize>,
    /// The kind of the piece.
    pub kind: TokenKind,
}
