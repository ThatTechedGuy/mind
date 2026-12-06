//! The character boundaries and the word boundaries of a text, for the movement of a caret.
//!
//! A character is one Unicode scalar value (`char`). The standard library has no grapheme
//! segmentation, and a library for it needs the approval of the owner. Thus a caret stops in
//! an emoji or a letter that has two or more scalar values, for example a flag.
//!
//! A word is one run of letters, digits, and `_`. Each other character that is not whitespace
//! is punctuation. A run of CJK letters is one word.
//!
//! Each function moves an offset that is in a character to the start of that character first.
//! An offset after the end of the text becomes the end of the text.

use std::ops::Range;

/// The classes of characters that give the word boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharacterClass {
    /// A space, a tab, a line break, or other Unicode whitespace.
    Whitespace,
    /// A letter, a digit, or `_`.
    Word,
    /// Each other character, also an emoji.
    Punctuation,
}

impl CharacterClass {
    /// Returns the class of a character.
    fn of(character: char) -> Self {
        if character.is_whitespace() {
            Self::Whitespace
        } else if character.is_alphanumeric() || character == '_' {
            Self::Word
        } else {
            Self::Punctuation
        }
    }
}

/// Returns the length in bytes of the run of `class` characters at the start of `text`.
fn measure_leading_run(text: &str, class: CharacterClass) -> usize {
    text.chars()
        .take_while(|character| CharacterClass::of(*character) == class)
        .map(char::len_utf8)
        .sum()
}

/// Returns the length in bytes of the run of `class` characters at the end of `text`.
fn measure_trailing_run(text: &str, class: CharacterClass) -> usize {
    text.chars()
        .rev()
        .take_while(|character| CharacterClass::of(*character) == class)
        .map(char::len_utf8)
        .sum()
}

/// Returns the offset before the character that ends at `byte_offset`.
///
/// Returns 0 at the start of the text.
pub fn find_previous_character_boundary(text: &str, byte_offset: usize) -> usize {
    let byte_offset = text.floor_char_boundary(byte_offset);
    let previous_character = text[..byte_offset].chars().next_back();
    byte_offset - previous_character.map_or(0, char::len_utf8)
}

/// Returns the offset after the character that starts at `byte_offset`.
///
/// Returns the length of the text at the end of the text.
pub fn find_next_character_boundary(text: &str, byte_offset: usize) -> usize {
    let byte_offset = text.floor_char_boundary(byte_offset);
    let next_character = text[byte_offset..].chars().next();
    byte_offset + next_character.map_or(0, char::len_utf8)
}

/// Returns the offset that Option+Left of macOS goes to.
///
/// The offset moves back across whitespace. Then it moves back across one run of word
/// characters or one run of punctuation.
pub fn find_previous_word_boundary(text: &str, byte_offset: usize) -> usize {
    let byte_offset = text.floor_char_boundary(byte_offset);
    let before_whitespace =
        byte_offset - measure_trailing_run(&text[..byte_offset], CharacterClass::Whitespace);
    let text_before = &text[..before_whitespace];
    let Some(previous_character) = text_before.chars().next_back() else {
        return before_whitespace;
    };
    before_whitespace - measure_trailing_run(text_before, CharacterClass::of(previous_character))
}

/// Returns the offset that Option+Right of macOS goes to.
///
/// The offset moves forward across whitespace. Then it moves forward across one run of word
/// characters or one run of punctuation.
pub fn find_next_word_boundary(text: &str, byte_offset: usize) -> usize {
    let byte_offset = text.floor_char_boundary(byte_offset);
    let after_whitespace =
        byte_offset + measure_leading_run(&text[byte_offset..], CharacterClass::Whitespace);
    let text_after = &text[after_whitespace..];
    let Some(next_character) = text_after.chars().next() else {
        return after_whitespace;
    };
    after_whitespace + measure_leading_run(text_after, CharacterClass::of(next_character))
}

/// Returns the range that a double-click at `byte_offset` selects.
///
/// The range is the run of one character class around the offset. The character after the
/// offset gives the class. When that character is whitespace or the offset is at the end of
/// the text, a word or punctuation before the offset gives the class. Thus a double-click on
/// the right half of the last letter selects the word.
///
/// Returns an empty range for an empty text.
pub fn find_word_range_at(text: &str, byte_offset: usize) -> Range<usize> {
    let byte_offset = text.floor_char_boundary(byte_offset);
    let class_after = text[byte_offset..].chars().next().map(CharacterClass::of);
    let class_before = text[..byte_offset]
        .chars()
        .next_back()
        .map(CharacterClass::of);
    let class = match (class_before, class_after) {
        (Some(class_before), Some(CharacterClass::Whitespace) | None) => class_before,
        (_, Some(class_after)) => class_after,
        (None, None) => return 0..0,
    };
    let start = byte_offset - measure_trailing_run(&text[..byte_offset], class);
    let end = byte_offset + measure_leading_run(&text[byte_offset..], class);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `a` is the byte 0, `é` the bytes 1..3, `日` the bytes 3..6, `😀` the bytes 6..10, and `b`
    /// the byte 10.
    const MIXED_TEXT: &str = "aé日😀b";

    /// The bytes: `é` 0..2, `日` 2..5, a space 5, `😀` 6..10, `!!` 10..12, a space 12, `x` 13.
    const WORDS_TEXT: &str = "é日 😀!! x";

    #[test]
    fn next_character_boundary_steps_over_each_character() {
        let steps = [(0, 1), (1, 3), (3, 6), (6, 10), (10, 11), (11, 11)];
        for (from, to) in steps {
            assert_eq!(find_next_character_boundary(MIXED_TEXT, from), to);
        }
    }

    #[test]
    fn previous_character_boundary_steps_over_each_character() {
        let steps = [(11, 10), (10, 6), (6, 3), (3, 1), (1, 0), (0, 0)];
        for (from, to) in steps {
            assert_eq!(find_previous_character_boundary(MIXED_TEXT, from), to);
        }
    }

    #[test]
    fn character_movement_starts_at_the_start_of_a_divided_character() {
        // Byte 8 is in `😀` (6..10). The offset becomes 6 first.
        assert_eq!(find_next_character_boundary(MIXED_TEXT, 8), 10);
        assert_eq!(find_previous_character_boundary(MIXED_TEXT, 8), 3);
        // An offset after the end becomes the end.
        assert_eq!(find_next_character_boundary(MIXED_TEXT, 99), 11);
        assert_eq!(find_previous_character_boundary(MIXED_TEXT, 99), 10);
    }

    #[test]
    fn character_movement_in_an_empty_text_stays_at_zero() {
        assert_eq!(find_next_character_boundary("", 0), 0);
        assert_eq!(find_previous_character_boundary("", 0), 0);
    }

    #[test]
    fn next_word_boundary_goes_to_the_end_of_the_word() {
        // "one two": `one` 0..3, a space 3, `two` 4..7.
        assert_eq!(find_next_word_boundary("one two", 0), 3);
        assert_eq!(find_next_word_boundary("one two", 1), 3);
        assert_eq!(find_next_word_boundary("one two", 3), 7);
        assert_eq!(find_next_word_boundary("one two", 4), 7);
        assert_eq!(find_next_word_boundary("one two", 7), 7);
    }

    #[test]
    fn previous_word_boundary_goes_to_the_start_of_the_word() {
        assert_eq!(find_previous_word_boundary("one two", 7), 4);
        assert_eq!(find_previous_word_boundary("one two", 5), 4);
        assert_eq!(find_previous_word_boundary("one two", 4), 0);
        assert_eq!(find_previous_word_boundary("one two", 3), 0);
        assert_eq!(find_previous_word_boundary("one two", 0), 0);
    }

    #[test]
    fn word_boundaries_keep_words_and_punctuation_apart() {
        assert_eq!(WORDS_TEXT.len(), 14);
        // `é日` is one word, also with the CJK letter.
        assert_eq!(find_next_word_boundary(WORDS_TEXT, 0), 5);
        // After the space, `😀!!` is one run of punctuation.
        assert_eq!(find_next_word_boundary(WORDS_TEXT, 5), 12);
        assert_eq!(find_next_word_boundary(WORDS_TEXT, 6), 12);
        assert_eq!(find_next_word_boundary(WORDS_TEXT, 12), 14);

        assert_eq!(find_previous_word_boundary(WORDS_TEXT, 14), 13);
        assert_eq!(find_previous_word_boundary(WORDS_TEXT, 13), 6);
        assert_eq!(find_previous_word_boundary(WORDS_TEXT, 10), 6);
        assert_eq!(find_previous_word_boundary(WORDS_TEXT, 6), 0);
    }

    #[test]
    fn word_boundary_stops_between_a_word_and_punctuation_with_no_space() {
        // "a_b(c)": `a_b` 0..3, `(` 3, `c` 4, `)` 5.
        assert_eq!(find_next_word_boundary("a_b(c)", 0), 3);
        assert_eq!(find_next_word_boundary("a_b(c)", 3), 4);
        assert_eq!(find_previous_word_boundary("a_b(c)", 6), 5);
        assert_eq!(find_previous_word_boundary("a_b(c)", 5), 4);
        assert_eq!(find_previous_word_boundary("a_b(c)", 3), 0);
    }

    #[test]
    fn word_movement_across_only_whitespace_goes_to_the_end_of_the_text() {
        assert_eq!(find_next_word_boundary("ab  \n", 2), 5);
        assert_eq!(find_previous_word_boundary(" \tab", 2), 0);
        assert_eq!(find_next_word_boundary("", 0), 0);
        assert_eq!(find_previous_word_boundary("", 0), 0);
    }

    #[test]
    fn word_movement_starts_at_the_start_of_a_divided_character() {
        // Byte 3 is in `日` (2..5). The offset becomes 2 first.
        assert_eq!(find_next_word_boundary(WORDS_TEXT, 3), 5);
        assert_eq!(find_previous_word_boundary(WORDS_TEXT, 3), 0);
    }

    #[test]
    fn word_range_is_the_word_around_the_offset() {
        // "one tw日 x": `one` 0..3, a space 3, `tw日` 4..9, a space 9, `x` 10.
        let text = "one tw日 x";
        assert_eq!(find_word_range_at(text, 0), 0..3);
        assert_eq!(find_word_range_at(text, 2), 0..3);
        assert_eq!(find_word_range_at(text, 4), 4..9);
        assert_eq!(find_word_range_at(text, 6), 4..9);
        // Byte 7 is in `日`.
        assert_eq!(find_word_range_at(text, 7), 4..9);
    }

    #[test]
    fn word_range_at_the_end_of_a_word_is_that_word() {
        let text = "one tw日 x";
        // The offset 3 has a word before it and a space after it.
        assert_eq!(find_word_range_at(text, 3), 0..3);
        assert_eq!(find_word_range_at(text, 9), 4..9);
        // The end of the text.
        assert_eq!(find_word_range_at(text, 11), 10..11);
        assert_eq!(find_word_range_at(text, 99), 10..11);
    }

    #[test]
    fn word_range_between_two_spaces_is_the_run_of_whitespace() {
        // "a   b": the spaces are the bytes 1..4.
        assert_eq!(find_word_range_at("a   b", 2), 1..4);
        assert_eq!(find_word_range_at("  ", 0), 0..2);
        assert_eq!(find_word_range_at("  ", 2), 0..2);
    }

    #[test]
    fn word_range_of_punctuation_is_the_run_of_punctuation() {
        // `😀!!` is the bytes 6..12 of the text.
        assert_eq!(find_word_range_at(WORDS_TEXT, 6), 6..12);
        assert_eq!(find_word_range_at(WORDS_TEXT, 10), 6..12);
        // Between a word and punctuation, the character after the offset wins.
        assert_eq!(find_word_range_at("ab!!", 2), 2..4);
    }

    #[test]
    fn word_range_of_an_empty_text_is_empty() {
        assert_eq!(find_word_range_at("", 0), 0..0);
        assert_eq!(find_word_range_at("", 5), 0..0);
    }
}
