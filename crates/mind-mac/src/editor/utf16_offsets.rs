//! The conversions between UTF-8 byte offsets and UTF-16 code-unit offsets of a text.
//!
//! The model and the operations count in UTF-8 bytes. The IME protocol of GPUI counts in UTF-16
//! code units.

use std::ops::Range;

/// Returns the number of UTF-16 code units before a byte offset of `text`.
///
/// An offset after the end of the text becomes the end of the text.
/// An offset in a character becomes the start of that character.
pub fn convert_byte_offset_to_utf16_offset(text: &str, byte_offset: usize) -> usize {
    let character_boundary = text.floor_char_boundary(byte_offset);
    text[..character_boundary]
        .chars()
        .map(char::len_utf16)
        .sum()
}

/// Returns the number of UTF-8 bytes before a UTF-16 offset of `text`.
///
/// An offset after the end of the text becomes the end of the text.
/// An offset between the two code units of a character becomes the start of that character.
pub fn convert_utf16_offset_to_byte_offset(text: &str, utf16_offset: usize) -> usize {
    let mut utf16_offset_of_character = 0;
    for (byte_offset, character) in text.char_indices() {
        let utf16_offset_after_character = utf16_offset_of_character + character.len_utf16();
        if utf16_offset_after_character > utf16_offset {
            return byte_offset;
        }
        utf16_offset_of_character = utf16_offset_after_character;
    }
    text.len()
}

/// Returns a byte range of `text` as a range of UTF-16 code units.
///
/// Each end of the range clamps as [`convert_byte_offset_to_utf16_offset`] tells.
/// A range that ends before its start becomes an empty range at its start.
pub fn convert_byte_range_to_utf16_range(text: &str, byte_range: Range<usize>) -> Range<usize> {
    let start = convert_byte_offset_to_utf16_offset(text, byte_range.start);
    let end = convert_byte_offset_to_utf16_offset(text, byte_range.end);
    start..end.max(start)
}

/// Returns a range of UTF-16 code units of `text` as a byte range.
///
/// Each end of the range clamps as [`convert_utf16_offset_to_byte_offset`] tells.
/// A range that ends before its start becomes an empty range at its start.
pub fn convert_utf16_range_to_byte_range(text: &str, utf16_range: Range<usize>) -> Range<usize> {
    let start = convert_utf16_offset_to_byte_offset(text, utf16_range.start);
    let end = convert_utf16_offset_to_byte_offset(text, utf16_range.end);
    start..end.max(start)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `a` has 1 byte and 1 unit. `é` has 2 bytes and 1 unit. `日` has 3 bytes and 1 unit.
    /// `😀` has 4 bytes and 2 units. `b` has 1 byte and 1 unit.
    const MIXED_TEXT: &str = "aé日😀b";

    /// Each character boundary of `MIXED_TEXT` as (byte offset, UTF-16 offset).
    const BOUNDARIES: [(usize, usize); 6] = [(0, 0), (1, 1), (3, 2), (6, 3), (10, 5), (11, 6)];

    #[test]
    fn text_has_the_lengths_that_the_boundaries_assume() {
        assert_eq!(MIXED_TEXT.len(), 11);
        assert_eq!(MIXED_TEXT.encode_utf16().count(), 6);
    }

    #[test]
    fn each_boundary_converts_in_the_two_directions() {
        for (byte_offset, utf16_offset) in BOUNDARIES {
            assert_eq!(
                convert_byte_offset_to_utf16_offset(MIXED_TEXT, byte_offset),
                utf16_offset
            );
            assert_eq!(
                convert_utf16_offset_to_byte_offset(MIXED_TEXT, utf16_offset),
                byte_offset
            );
        }
    }

    #[test]
    fn byte_offset_in_a_character_becomes_the_start_of_the_character() {
        // Byte 2 is in `é`, which starts at byte 1.
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 2), 1);
        // Bytes 4 and 5 are in `日`, which starts at byte 3.
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 4), 2);
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 5), 2);
        // Bytes 7 to 9 are in `😀`, which starts at byte 6.
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 7), 3);
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 9), 3);
    }

    #[test]
    fn utf16_offset_between_two_surrogates_becomes_the_start_of_the_character() {
        // Unit 4 is the second code unit of `😀`, which starts at byte 6.
        assert_eq!(convert_utf16_offset_to_byte_offset(MIXED_TEXT, 4), 6);
    }

    #[test]
    fn offset_after_the_end_becomes_the_end() {
        assert_eq!(convert_byte_offset_to_utf16_offset(MIXED_TEXT, 12), 6);
        assert_eq!(
            convert_byte_offset_to_utf16_offset(MIXED_TEXT, usize::MAX),
            6
        );
        assert_eq!(convert_utf16_offset_to_byte_offset(MIXED_TEXT, 7), 11);
        assert_eq!(
            convert_utf16_offset_to_byte_offset(MIXED_TEXT, usize::MAX),
            11
        );
    }

    #[test]
    fn empty_text_has_only_the_offset_zero() {
        assert_eq!(convert_byte_offset_to_utf16_offset("", 0), 0);
        assert_eq!(convert_byte_offset_to_utf16_offset("", 3), 0);
        assert_eq!(convert_utf16_offset_to_byte_offset("", 0), 0);
        assert_eq!(convert_utf16_offset_to_byte_offset("", 3), 0);
    }

    #[test]
    fn ranges_convert_each_end() {
        // `日😀` is the bytes 3..10 and the units 2..5.
        assert_eq!(convert_byte_range_to_utf16_range(MIXED_TEXT, 3..10), 2..5);
        assert_eq!(convert_utf16_range_to_byte_range(MIXED_TEXT, 2..5), 3..10);
        // A range that divides `😀` at its end stops before `😀`.
        assert_eq!(convert_utf16_range_to_byte_range(MIXED_TEXT, 2..4), 3..6);
        assert_eq!(convert_byte_range_to_utf16_range(MIXED_TEXT, 3..8), 2..3);
    }

    #[test]
    fn range_after_the_end_becomes_an_empty_range_at_the_end() {
        assert_eq!(convert_utf16_range_to_byte_range(MIXED_TEXT, 9..12), 11..11);
        assert_eq!(convert_byte_range_to_utf16_range(MIXED_TEXT, 20..30), 6..6);
    }

    #[test]
    fn range_that_ends_before_its_start_becomes_empty_at_its_start() {
        let reversed_utf16_range = Range { start: 5, end: 2 };
        assert_eq!(
            convert_utf16_range_to_byte_range(MIXED_TEXT, reversed_utf16_range),
            10..10
        );
        let reversed_byte_range = Range { start: 10, end: 3 };
        assert_eq!(
            convert_byte_range_to_utf16_range(MIXED_TEXT, reversed_byte_range),
            5..5
        );
    }
}
