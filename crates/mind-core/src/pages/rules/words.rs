//! What: This file is responsible for the words of a search. It gives the words of a text, and it
//! tells when two words are one typing error apart.
//! Why: a search must find "meeting" for "meetnig". The titles, the text, and the table of the
//! words must use the same words, or a near match in one is not a near match in the other.
//! How: a word is a run of letters and digits, as in the full-text index. It is compared in small
//! letters with no accents. One typing error is one letter that is wrong, missing, or too many, or
//! two letters next to each other that changed places. Only a word of four letters or more has
//! near words, because a shorter word is near to too many others.

use std::{collections::BTreeSet, ops::Range};

use nucleo_matcher::chars::{normalize, to_lower_case};

/// The least letters of a word that a typed word can be near to.
const SHORTEST: usize = 4;

/// The most letters of such a word. A longer run is not a word, such as a code or a text in
/// Japanese, which has no spaces.
const LONGEST: usize = 32;

/// `letter` as the search compares it: small, with no accent.
pub(in crate::pages) fn letter(letter: char) -> char {
    // `normalize` knows only some of the capital letters with an accent, thus this makes it small first.
    normalize(to_lower_case(letter))
}

/// The letters of `word` as the search compares them.
pub(in crate::pages) fn letters(word: &str) -> impl Iterator<Item = char> {
    word.chars().map(letter)
}

/// The byte ranges of the words of `text`, in their order.
pub(in crate::pages) fn words(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut rest = 0;
    std::iter::from_fn(move || {
        let start = rest + text[rest..].find(char::is_alphanumeric)?;
        let len = text[start..].find(|letter: char| !letter.is_alphanumeric());
        rest = len.map_or(text.len(), |len| start + len);
        Some(start..rest)
    })
}

/// The words of `text` that a typed word can be near to, each one time. Each has three texts: its
/// letters as the search compares them, the same letters in the opposite order, and the word in small
/// letters, which the full-text index knows. They are JSON, for the triggers of the database.
pub(crate) fn search_words(text: &str) -> String {
    let words: BTreeSet<(String, String)> = words(text)
        // A letter has one byte or more, thus this skips most of the short words at once.
        .filter(|word| word.len() >= SHORTEST)
        .map(|word| {
            let word = &text[word];
            (letters(word).collect(), word.to_lowercase())
        })
        .filter(|(word, _): &(String, _)| (SHORTEST..=LONGEST).contains(&word.chars().count()))
        .collect();
    // A word has only letters and digits, thus it needs no escapes.
    let rows: Vec<String> = words
        .iter()
        .map(|(word, shown)| {
            let reversed: String = word.chars().rev().collect();
            format!(r#"["{word}","{reversed}","{shown}"]"#)
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// True when `word` is `typed` with one typing error. Both have the letters of `letters`. False
/// when the two are equal.
pub(in crate::pages) fn is_near(typed: &[char], word: &[char]) -> bool {
    if word.len() < SHORTEST || typed.len().abs_diff(word.len()) > 1 {
        return false;
    }
    let same = |(a, b): &(&char, &char)| a == b;
    let start = typed.iter().zip(word).take_while(same).count();
    let (typed, word) = (&typed[start..], &word[start..]);
    let end = typed.iter().rev().zip(word.iter().rev());
    let end = end.take_while(same).count();
    match (&typed[..typed.len() - end], &word[..word.len() - end]) {
        ([], []) => false,
        ([] | [_], [] | [_]) => true,
        ([a, b], [c, d]) => a == d && b == c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_near, letters, search_words, words};

    #[test]
    fn a_word_with_one_typing_error_is_near() {
        let cases = [
            ("meetnig", "meeting", true),
            ("meetin", "meeting", true),
            ("meetting", "meeting", true),
            ("neeting", "meeting", true),
            ("meetinh", "meeting", true),
            ("emeting", "meeting", true),
            ("mlk", "milk", true),
            ("resume", "Résumés", true),
            ("čapke", "Čapek", true),
            // Two errors, the same word, and a word of three letters.
            ("mteenig", "meeting", false),
            ("meting", "meetings", false),
            ("meeting", "Meeting", false),
            ("the", "tea", false),
            ("teas", "tea", false),
            ("aabb", "bbaa", false),
        ];
        for (typed, word, near) in cases {
            let (typed_letters, word_letters): (Vec<_>, Vec<_>) =
                (letters(typed).collect(), letters(word).collect());
            assert_eq!(
                is_near(&typed_letters, &word_letters),
                near,
                "{typed} {word}"
            );
        }
    }

    #[test]
    fn the_words_of_a_text_are_runs_of_letters_and_digits() {
        let text = "Café-crème, 2026! x";
        let found: Vec<_> = words(text).map(|word| &text[word]).collect();
        assert_eq!(found, ["Café", "crème", "2026", "x"]);
        assert_eq!(
            search_words("Café the café 2026 Cafe"),
            r#"[["2026","6202","2026"],["cafe","efac","cafe"],["cafe","efac","café"]]"#
        );
    }
}
