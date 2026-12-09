//! What: the change of offsets between UTF-8 bytes and UTF-16 code units.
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
