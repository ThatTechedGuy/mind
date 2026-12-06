//! The signatures of the code colours module: the colours of a code block (PRD E10).

use std::ops::Range;

/// The name of each language that Mind gives colours to, as the text after the opening fence.
///
/// This is the list of tech plan section 1, "Languages". The language menu shows these names.
pub const CODE_LANGUAGE_NAMES: [&str; 26] = [
    "typescript",
    "tsx",
    "javascript",
    "jsx",
    "html",
    "css",
    "rust",
    "c",
    "cpp",
    "java",
    "kotlin",
    "yaml",
    "json",
    "bash",
    "python",
    "go",
    "swift",
    "sql",
    "toml",
    "markdown",
    "ruby",
    "php",
    "csharp",
    "dockerfile",
    "diff",
    "xml",
];

/// The kind of a piece of code. The theme of each app gives one colour to each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodeTokenKind {
    /// A comment.
    Comment,
    /// A word of the language, for example `fn` or `return`.
    Keyword,
    /// A text in quotation marks.
    String,
    /// A number.
    Number,
    /// A constant or a value of the language, for example `true` or `MAX_SIZE`.
    Constant,
    /// The name of a function or of a method.
    Function,
    /// The name of a type.
    Type,
    /// The name of a variable or of a parameter.
    Variable,
    /// The name of a field, or a key in JSON, YAML, or TOML.
    Property,
    /// An operator, for example `+` or `=>`.
    Operator,
    /// A bracket, a comma, or a different punctuation mark.
    Punctuation,
    /// The name of a tag in HTML, XML, or JSX.
    Tag,
    /// The name of an attribute in HTML, XML, or JSX.
    Attribute,
    /// A line that a diff adds.
    DiffAddition,
    /// A line that a diff removes.
    DiffDeletion,
}

/// A range of code and the kind of its token.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeColourRange {
    byte_range: Range<usize>,
    token_kind: CodeTokenKind,
}

impl CodeColourRange {
    /// Makes a colour range on the bytes `byte_range` of the code.
    pub fn new(byte_range: Range<usize>, token_kind: CodeTokenKind) -> Self {
        Self {
            byte_range,
            token_kind,
        }
    }

    /// Returns the range, in UTF-8 bytes of the code.
    pub fn byte_range(&self) -> Range<usize> {
        self.byte_range.clone()
    }

    /// Returns the kind of the token.
    pub fn token_kind(&self) -> CodeTokenKind {
        self.token_kind
    }
}

/// Finds the tokens of code. The two devices show the same colours.
///
/// Call it off the UI thread.
pub trait CodeHighlighter {
    /// Returns the colour ranges of `code`, in the order of the code. No two ranges overlap.
    ///
    /// `language_name` is the text after the opening fence. The function accepts each name of
    /// [`CODE_LANGUAGE_NAMES`] in upper case and in lower case, and `zsh` for Bash.
    /// For each other name, it returns an empty list.
    fn highlight_code(&self, language_name: &str, code: &str) -> Vec<CodeColourRange>;
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn each_language_name_is_different_and_in_lower_case() {
        let names: HashSet<&str> = CODE_LANGUAGE_NAMES.into_iter().collect();
        assert_eq!(names.len(), 26);
        for name in CODE_LANGUAGE_NAMES {
            assert_eq!(name, name.to_lowercase());
        }
    }

    #[test]
    fn colour_range_gives_its_range_and_its_token_kind() {
        let colour_range = CodeColourRange::new(0..2, CodeTokenKind::Keyword);
        assert_eq!(colour_range.byte_range(), 0..2);
        assert_eq!(colour_range.token_kind(), CodeTokenKind::Keyword);
    }
}
