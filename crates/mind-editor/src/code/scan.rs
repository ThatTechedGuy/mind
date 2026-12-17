//! What: This file is responsible for the scanner. The scanner finds the coloured pieces of the
//! text of a code block.
//! Why: the editor colours a code block each time that its text changes. One pass over the
//! bytes is fast enough for each key, also for a long block, and it needs no parser.
//! How: `highlight` walks the bytes from the start to the end. At each byte it tries a
//! comment, a string, a number, a directive, and a word, in this order, with the `Rules` of the
//! language. A token starts and ends at an ASCII byte or at the end of the text, thus it is at
//! character boundaries. A markup language has its own walk for tags and attributes.

use super::{Language, Token, TokenKind, rules::Rules};

/// The coloured pieces of `text` in `language`, in the order of the text, with no overlap.
/// Text that has no colour, such as spaces and names, has no token.
pub fn highlight(text: &str, language: Language) -> Vec<Token> {
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        at: 0,
        rules: super::rules::of(language),
        tokens: Vec::new(),
    };
    match scanner.rules.markup {
        true => scanner.markup(),
        false => scanner.code(),
    }
    scanner.tokens
}

/// The state of one scan.
struct Scanner<'a> {
    /// The bytes of the text.
    bytes: &'a [u8],
    /// The byte where the scan is.
    at: usize,
    /// The rules of the language.
    rules: &'static Rules,
    /// The tokens so far.
    tokens: Vec<Token>,
}

impl Scanner<'_> {
    /// Adds a token from `start` to the current byte, and keeps it when it is not empty.
    fn push(&mut self, start: usize, kind: TokenKind) {
        if self.at > start {
            self.tokens.push(Token {
                range: start..self.at,
                kind,
            });
        }
    }

    /// True when the text at the current byte starts with `sign`.
    fn at_sign(&self, sign: &str) -> bool {
        self.bytes[self.at..].starts_with(sign.as_bytes())
    }

    /// Moves to the first byte after `sign`, from the current byte, or to the end of the text.
    fn skip_past(&mut self, sign: &str) {
        let rest = &self.bytes[self.at..];
        self.at += rest
            .windows(sign.len())
            .position(|window| window == sign.as_bytes())
            .map_or(rest.len(), |found| found + sign.len());
    }

    /// Moves to the next line break, or to the end of the text.
    fn skip_line(&mut self) {
        while self.at < self.bytes.len() && self.bytes[self.at] != b'\n' {
            self.at += 1;
        }
    }

    /// The first byte after the current byte that is not a space or a tab, or 0 at the end.
    fn next_sign(&self) -> u8 {
        self.bytes[self.at..]
            .iter()
            .copied()
            .find(|byte| !matches!(byte, b' ' | b'\t'))
            .unwrap_or(0)
    }

    /// True when `byte` can be in a word of the language.
    fn is_word(&self, byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_' || (self.rules.dash_words && byte == b'-')
    }

    /// The walk of a programming language.
    fn code(&mut self) {
        let rules = self.rules;
        while self.at < self.bytes.len() {
            let start = self.at;
            let byte = self.bytes[start];
            if rules.line_comments.iter().any(|sign| self.at_sign(sign)) {
                self.skip_line();
                self.push(start, TokenKind::Comment);
            } else if let Some((open, close)) =
                rules.block_comment.filter(|(open, _)| self.at_sign(open))
            {
                self.at += open.len();
                self.skip_past(close);
                self.push(start, TokenKind::Comment);
            } else if rules.triple_quotes && (self.at_sign("\"\"\"") || self.at_sign("'''")) {
                let sign = if byte == b'"' { "\"\"\"" } else { "'''" };
                self.at += 3;
                self.skip_past(sign);
                self.push(start, TokenKind::String);
            } else if byte == b'\'' && rules.char_quote {
                self.char_literal();
            } else if rules.quotes.contains(&byte) {
                self.string(byte);
                let kind = match rules.properties && self.next_sign() == b':' {
                    true => TokenKind::Property,
                    false => TokenKind::String,
                };
                self.push(start, kind);
            } else if byte.is_ascii_digit() {
                self.number();
            } else if byte == b'#' && rules.hash_directives && self.line_start(start) {
                self.at += 1;
                while self.at < self.bytes.len() && self.bytes[self.at].is_ascii_alphabetic() {
                    self.at += 1;
                }
                self.push(start, TokenKind::Keyword);
            } else if byte.is_ascii_alphabetic() || byte == b'_' {
                self.word();
            } else {
                self.at += 1;
            }
        }
    }

    /// True when only spaces come before `at` on its line.
    fn line_start(&self, at: usize) -> bool {
        self.bytes[..at]
            .iter()
            .rev()
            .take_while(|byte| **byte != b'\n')
            .all(|byte| matches!(byte, b' ' | b'\t'))
    }

    /// Moves past a string that starts with `quote` at the current byte. A string ends at its
    /// closing quote. When the language does not let the quote have many lines, it also ends at
    /// the line break, thus an open quote colours only one line.
    fn string(&mut self, quote: u8) {
        let multiline = self.rules.multiline_quotes.contains(&quote);
        self.at += 1;
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b'\\' => self.at += 2,
                b'\n' if !multiline => return,
                byte => {
                    self.at += 1;
                    if byte == quote {
                        return;
                    }
                }
            }
        }
        self.at = self.bytes.len();
    }

    /// A character such as `'a'` or `'\n'` is a string. Else, such as in the lifetime `'a` of
    /// Rust, the quote is only a sign.
    fn char_literal(&mut self) {
        let start = self.at;
        let rest = &self.bytes[start + 1..];
        // The longest character is an escape such as `'\u{10FFFF}'`. An escape such as `'\\'`
        // or `'\''` takes the byte after the backslash, thus the search starts after that byte.
        let first = if rest.first() == Some(&b'\\') { 2 } else { 1 };
        let close = rest
            .iter()
            .take(12)
            .enumerate()
            .skip(first)
            .find(|(_, byte)| matches!(byte, b'\'' | b'\n'));
        match close {
            Some((index, b'\''))
                if rest[0] == b'\\'
                    || std::str::from_utf8(&rest[..index])
                        .is_ok_and(|text| text.chars().count() == 1) =>
            {
                self.at = start + index + 2;
                self.push(start, TokenKind::String);
            }
            _ => self.at += 1,
        }
    }

    /// Moves past a number, such as `42`, `0x1F`, `1_000`, `2.5e3`, or `10px`.
    fn number(&mut self) {
        let start = self.at;
        // A digit at the end of a word, such as in `utf8`, is part of the word.
        if start > 0 && self.is_word(self.bytes[start - 1]) {
            self.at += 1;
            return;
        }
        while self.at < self.bytes.len() {
            let byte = self.bytes[self.at];
            let decimal =
                byte == b'.' && self.bytes.get(self.at + 1).is_some_and(u8::is_ascii_digit);
            if !(byte.is_ascii_alphanumeric() || byte == b'_' || decimal) {
                break;
            }
            self.at += 1;
        }
        self.push(start, TokenKind::Number);
    }

    /// Moves past a word and gives it the kind that the rules give it.
    fn word(&mut self) {
        let start = self.at;
        while self.at < self.bytes.len() && self.is_word(self.bytes[self.at]) {
            self.at += 1;
        }
        // A word is ASCII, thus it is valid UTF-8.
        let word = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or_default();
        let rules = self.rules;
        let is = |list: &[&str]| match rules.ignore_case {
            true => list.iter().any(|item| item.eq_ignore_ascii_case(word)),
            false => list.contains(&word),
        };
        let next = self.next_sign();
        let kind = if rules.properties && next == b':' {
            Some(TokenKind::Property)
        } else if is(rules.keywords) {
            Some(TokenKind::Keyword)
        } else if is(rules.constants) {
            Some(TokenKind::Constant)
        } else if is(rules.types)
            || (rules.capital_types && word.as_bytes()[0].is_ascii_uppercase())
        {
            Some(TokenKind::Type)
        } else if next == b'(' {
            Some(TokenKind::Function)
        } else {
            None
        };
        if let Some(kind) = kind {
            self.push(start, kind);
        }
    }

    /// The walk of a markup language, such as HTML: comments, tags with their attributes and
    /// values, and plain text between the tags.
    fn markup(&mut self) {
        while self.at < self.bytes.len() {
            let start = self.at;
            let next = self.bytes.get(start + 1).copied().unwrap_or(0);
            if self.at_sign("<!--") {
                self.skip_past("-->");
                self.push(start, TokenKind::Comment);
            } else if self.bytes[start] == b'<'
                && (next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?'))
            {
                self.tag();
            } else {
                self.at += 1;
            }
        }
    }

    /// Moves past a tag from its `<` to its `>`: the name is a tag, each name after it is an
    /// attribute, and each quoted value is a string.
    fn tag(&mut self) {
        let start = self.at;
        self.at += 1;
        while self.at < self.bytes.len()
            && !matches!(self.bytes[self.at], b' ' | b'\t' | b'\n' | b'>')
        {
            self.at += 1;
        }
        self.push(start, TokenKind::Tag);
        while self.at < self.bytes.len() {
            let start = self.at;
            match self.bytes[start] {
                b'>' => {
                    self.at += 1;
                    // `/>` is one sign.
                    let end = self.tokens.last().map_or(0, |token| token.range.end);
                    let start = match start > end && self.bytes[start - 1] == b'/' {
                        true => start - 1,
                        false => start,
                    };
                    self.push(start, TokenKind::Tag);
                    return;
                }
                quote @ (b'"' | b'\'') => {
                    self.string(quote);
                    self.push(start, TokenKind::String);
                }
                byte if self.is_word(byte) => {
                    while self.at < self.bytes.len()
                        && (self.is_word(self.bytes[self.at]) || self.bytes[self.at] == b':')
                    {
                        self.at += 1;
                    }
                    self.push(start, TokenKind::Attribute);
                }
                _ => self.at += 1,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text and the kind of each token, to compare with what a person sees.
    fn pieces(text: &str, language: Language) -> Vec<(&str, TokenKind)> {
        highlight(text, language)
            .into_iter()
            .map(|token| (&text[token.range], token.kind))
            .collect()
    }

    #[test]
    fn each_piece_of_rust_gets_its_kind() {
        use TokenKind::*;
        let text =
            "fn main() -> u8 {\n    let s = \"a\\\"b\"; // done\n    Some('x', '\\\\', 'a)\n}";
        assert_eq!(
            pieces(text, Language::Rust),
            [
                ("fn", Keyword),
                ("main", Function),
                ("u8", Type),
                ("let", Keyword),
                ("\"a\\\"b\"", String),
                ("// done", Comment),
                ("Some", Type),
                ("'x'", String),
                ("'\\\\'", String),
            ]
        );
    }

    /// Unit test: random text in each language gives tokens in order, with no overlap, not
    /// empty, at character boundaries. A slice of a token panics when the range is not valid.
    #[test]
    fn random_text_gives_valid_tokens() {
        let parts = [
            "fn", " ", "\n", "\"", "'", "`", "//", "/*", "*/", "#", "<", ">", "/>", "=", "é", "👍🏽",
            "\\", "1.5", "x", "Name", "(", ":", "-", "--", "\"\"\"", "<!--", "-->",
        ];
        let mut seed: u64 = 7;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..2000 {
            let text: String = (0..below(40)).map(|_| parts[below(parts.len())]).collect();
            for language in Language::ALL {
                let mut end = 0;
                for token in highlight(&text, language) {
                    assert!(
                        token.range.start >= end && token.range.end > token.range.start,
                        "{language:?} {text:?} {token:?}"
                    );
                    let _ = &text[token.range.clone()];
                    end = token.range.end;
                }
                assert!(end <= text.len(), "{language:?} {text:?}");
            }
        }
    }
}
