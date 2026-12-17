//! What: This file is responsible for the change of offsets between UTF-8 bytes and UTF-16 code
//! units.
//! Why: Rust text is UTF-8, but the text input of macOS gives and asks for ranges in UTF-16.
//! An emoji is 4 bytes and 2 UTF-16 units, and "é" is 2 bytes and 1 unit.
//! How: a walk over the characters of the text, which adds the length of each.

/// The byte offset in `text` of the UTF-16 offset `utf16`. An offset in the middle of a
/// character gives the end of that character. An offset after the end gives the end.
pub fn byte_offset(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (byte, character) in text.char_indices() {
        if units >= utf16 {
            return byte;
        }
        units += character.len_utf16();
    }
    text.len()
}

/// The UTF-16 offset of the byte offset `byte` in `text`, which is at a character boundary.
pub fn utf16_offset(text: &str, byte: usize) -> usize {
    text[..byte].chars().map(char::len_utf16).sum()
}

#[cfg(test)]
mod tests {
    use super::{byte_offset, utf16_offset};

    #[test]
    fn utf16_offsets_convert_to_byte_offsets_and_back() {
        // Bytes: "a" 0, "é" 1..3, "👍" 3..7, "e" 7, the separate accent 8..10, "b" 10.
        // UTF-16 units: "a" 0, "é" 1, "👍" 2..4, "e" 4, the accent 5, "b" 6.
        let text = "aé👍e\u{301}b";
        // A case: its name, the UTF-16 offset, and the byte offset.
        let cases = [
            ("the start", 0, 0),
            ("after one byte", 1, 1),
            ("after a two-byte letter", 2, 3),
            ("after an emoji", 4, 7),
            ("before a separate accent", 5, 8),
            ("after a separate accent", 6, 10),
            ("the end", 7, 11),
        ];
        for (name, utf16, byte) in cases {
            assert_eq!(byte_offset(text, utf16), byte, "{name}: to bytes");
            assert_eq!(utf16_offset(text, byte), utf16, "{name}: to UTF-16");
        }
        // An offset in the middle of the emoji gives its end, and one after the text its end.
        assert_eq!(byte_offset(text, 3), 7, "in the middle of an emoji");
        assert_eq!(byte_offset(text, 50), 11, "after the end");
        assert_eq!(byte_offset("", 2), 0, "an empty text");
    }
}
