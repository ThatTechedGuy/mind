//! What: This file is responsible for finding the language that the text of a code block looks
//! like.
//! Why: as in Notion, a code block that the user did not give a language gets the colours of
//! the language of its text. The user can still pick the language when this guess is wrong.
//! How: each language has a list of signs with a weight, such as `fn ` and `::` for Rust. The
//! language with the highest sum wins. JSON and YAML have no keywords, thus `detect` checks
//! their shape. Only the start of the text counts, thus a long block costs no more.

use super::Language;

/// The bytes at the start of the text that `detect` reads.
const SAMPLE: usize = 2000;

/// The signs of each language and their weights. A sign that only one language uses weighs
/// more than a sign that many use.
const SIGNS: &[(Language, &[(&str, u32)])] = &[
    (
        Language::Rust,
        &[
            ("fn ", 3),
            ("let mut ", 4),
            ("::", 1),
            ("-> ", 1),
            ("impl ", 3),
            ("pub fn", 4),
            ("&self", 4),
            ("println!", 4),
            ("use std", 4),
            ("#[derive", 4),
            ("Option<", 2),
        ],
    ),
    (
        Language::Python,
        &[
            ("def ", 3),
            ("elif ", 4),
            ("self.", 2),
            ("print(", 2),
            ("None", 1),
            ("import ", 1),
            ("__init__", 4),
            (" in range(", 4),
            ("lambda ", 2),
            ("):\n", 2),
        ],
    ),
    (
        Language::JavaScript,
        &[
            ("const ", 2),
            ("function", 2),
            ("=> ", 2),
            ("console.log", 4),
            ("require(", 3),
            ("document.", 3),
            ("===", 3),
            ("let ", 1),
            ("export default", 2),
        ],
    ),
    (
        Language::TypeScript,
        &[
            (": string", 4),
            (": number", 4),
            ("interface ", 2),
            ("export type", 4),
            (": boolean", 4),
            ("const ", 1),
            ("=> ", 1),
            ("import {", 1),
            ("as const", 3),
        ],
    ),
    (
        Language::Go,
        &[
            ("func ", 2),
            ("package ", 3),
            (":= ", 3),
            ("fmt.", 4),
            ("go func", 4),
            ("err != nil", 5),
        ],
    ),
    (
        Language::C,
        &[
            ("#include", 3),
            ("int main", 3),
            ("printf(", 3),
            ("malloc(", 4),
            ("->", 1),
            ("void ", 1),
        ],
    ),
    (
        Language::Cpp,
        &[
            ("std::", 5),
            ("#include <iostream>", 5),
            ("cout", 3),
            ("template<", 4),
            ("nullptr", 4),
            ("#include", 1),
        ],
    ),
    (
        Language::CSharp,
        &[
            ("using System", 6),
            ("Console.Write", 6),
            ("{ get;", 5),
            ("namespace ", 2),
            ("public class", 1),
        ],
    ),
    (
        Language::Java,
        &[
            ("public static void main", 6),
            ("System.out", 6),
            ("import java.", 6),
            ("@Override", 4),
            ("public class", 2),
        ],
    ),
    (
        Language::Kotlin,
        &[("fun ", 4), ("val ", 2), ("data class", 5), ("println(", 1)],
    ),
    (
        Language::Swift,
        &[
            ("import SwiftUI", 6),
            ("import Foundation", 5),
            ("guard ", 3),
            (": View", 4),
            ("func ", 2),
            ("let ", 1),
            ("var ", 1),
        ],
    ),
    (
        Language::Ruby,
        &[
            ("def ", 2),
            ("\nend", 3),
            ("puts ", 4),
            ("require '", 4),
            ("attr_accessor", 6),
            (" do |", 5),
            ("elsif ", 5),
        ],
    ),
    (
        Language::Shell,
        &[
            ("#!/bin/", 6),
            ("echo ", 3),
            ("sudo ", 4),
            ("$ ", 2),
            ("fi\n", 3),
            ("brew ", 4),
            ("npm ", 3),
            ("cd ", 2),
            ("export ", 1),
            ("git ", 3),
            ("cargo ", 3),
            ("apt ", 4),
            (" | ", 1),
            (" && ", 1),
        ],
    ),
    (
        Language::Html,
        &[
            ("</", 2),
            ("<div", 4),
            ("<!DOCTYPE", 6),
            ("<html", 6),
            ("<p>", 3),
            ("href=", 4),
            ("class=\"", 3),
        ],
    ),
    (
        Language::Css,
        &[
            ("px;", 4),
            ("color:", 3),
            ("margin:", 4),
            ("padding:", 4),
            ("display:", 4),
            ("@media", 5),
            ("font-", 2),
        ],
    ),
];

/// The signs of SQL. SQL has no capitals of its own, thus they are compared in lowercase.
const SQL_SIGNS: &[(&str, u32)] = &[
    ("select ", 4),
    (" from ", 2),
    ("where ", 2),
    ("insert into", 6),
    ("create table", 6),
    ("update ", 1),
    (" join ", 3),
    ("group by", 4),
    ("order by", 3),
];

/// The language that `text` looks like, or `None` when no language has a sign in it.
pub fn detect(text: &str) -> Option<Language> {
    let sample = &text[..text.floor_char_boundary(SAMPLE)];
    let trimmed = sample.trim();
    if trimmed.is_empty() {
        return None;
    }
    if looks_like_json(trimmed) {
        return Some(Language::Json);
    }
    let lower = sample.to_ascii_lowercase();
    let score = |signs: &[(&str, u32)], text: &str| -> u32 {
        signs
            .iter()
            .filter(|(sign, _)| text.contains(sign))
            .map(|(_, weight)| weight)
            .sum()
    };
    let best = SIGNS
        .iter()
        .map(|(language, signs)| (*language, score(signs, sample)))
        .chain([(Language::Sql, score(SQL_SIGNS, &lower))])
        // The first of two equal scores wins, in the order of the list.
        .fold(
            None,
            |best: Option<(Language, u32)>, (language, score)| match best {
                Some((_, top)) if top >= score => best,
                _ if score > 0 => Some((language, score)),
                _ => best,
            },
        );
    // TypeScript is JavaScript with types, thus it wins only with a sign of its own.
    let best = best.map(|(language, score)| match language {
        Language::TypeScript if score < 3 => Language::JavaScript,
        _ => language,
    });
    best.or_else(|| looks_like_yaml(sample).then_some(Language::Yaml))
}

/// True when `text` starts with `{` or `[` and has a quoted key, and no `;`.
fn looks_like_json(text: &str) -> bool {
    matches!(text.as_bytes()[0], b'{' | b'[') && text.contains("\":") && !text.contains(';')
}

/// True when each line that is not empty or a comment is a `key: value`, a `- item`, or `---`.
fn looks_like_yaml(text: &str) -> bool {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .peekable();
    lines.peek().is_some()
        && lines.all(|line| {
            line == "---"
                || line.starts_with("- ")
                || line
                    .split_once(": ")
                    .is_some_and(|(key, _)| !key.contains(' '))
                || line.ends_with(':') && !line.contains(' ')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_finds_the_language_of_common_code() {
        let cases = [
            ("fn main() {\n    let mut x = 1;\n}", Some(Language::Rust)),
            ("def add(a, b):\n    return a + b", Some(Language::Python)),
            (
                "const x = () => console.log(1);",
                Some(Language::JavaScript),
            ),
            (
                "const x: number = 1;\nexport type A = string;",
                Some(Language::TypeScript),
            ),
            (
                "package main\n\nfunc main() {\n\tfmt.Println(1)\n}",
                Some(Language::Go),
            ),
            ("SELECT name FROM users WHERE id = 1;", Some(Language::Sql)),
            ("{\n  \"name\": \"Mind\"\n}", Some(Language::Json)),
            (
                "name: Mind\nversion: 1\ntags:\n  - notes",
                Some(Language::Yaml),
            ),
            ("<div class=\"a\">Hi</div>", Some(Language::Html)),
            ("git commit -m 'x' && git push", Some(Language::Shell)),
            ("A plain sentence", None),
        ];
        for (text, language) in cases {
            assert_eq!(detect(text), language, "{text}");
        }
    }
}
