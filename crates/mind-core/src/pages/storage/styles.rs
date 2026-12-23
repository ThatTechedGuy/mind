//! What: This file is responsible for the bytes of the styles of a block. They are in the `styles`
//! column.
//! Why: most blocks have no styles, thus the column must cost nothing for them, and a styled
//! block must cost a few bytes, not one row for each span.
//! How: a block with no styles has no bytes. Each span is: the gap after the span before it
//! and its length, as LEB128 numbers; the byte of its marks; the codes of its text colour and
//! of its highlight; and the length of its link and the UTF-8 bytes of the link, with length 0
//! for no link. `decode` refuses bytes that do not fit the text, because they are damage.
//! `linked_pages` reads only the links, for the trigger that keeps the `link` table.

use std::{collections::BTreeSet, sync::Arc};

use mind_editor::{Colour, InlineStyle, Marks, Span, Spans, link::page_of};

/// The bytes of `spans` for the database. Empty for a block with no styles.
pub(super) fn encode(spans: &Spans) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut end = 0;
    for Span { range, style } in spans.iter() {
        write_number(&mut bytes, range.start - end);
        write_number(&mut bytes, range.len());
        end = range.end;
        let link = style.link.as_deref().unwrap_or_default();
        bytes.extend([
            style.marks.bits(),
            style.colour.code(),
            style.highlight.code(),
        ]);
        write_number(&mut bytes, link.len());
        bytes.extend(link.as_bytes());
    }
    bytes
}

/// The spans of the bytes of the database, for a block with `text`. `None` when the bytes are
/// not spans of this text.
pub(super) fn decode(mut bytes: &[u8], text: &str) -> Option<Spans> {
    let mut spans = Vec::new();
    let mut end = 0usize;
    while !bytes.is_empty() {
        let start = end.checked_add(read_number(&mut bytes)?)?;
        end = start.checked_add(read_number(&mut bytes)?)?;
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return None;
        }
        let [marks, colour, highlight] = *read(&mut bytes, 3)? else {
            unreachable!("`read` gives 3 bytes")
        };
        let len = read_number(&mut bytes)?;
        let link = match len {
            0 => None,
            _ => Some(Arc::from(str::from_utf8(read(&mut bytes, len)?).ok()?)),
        };
        let style = InlineStyle {
            marks: Marks::from_bits(marks)?,
            colour: Colour::from_code(colour)?,
            highlight: Colour::from_code(highlight)?,
            link,
        };
        spans.push(Span {
            range: start..end,
            style,
        });
    }
    Spans::from_spans(spans)
}

/// The ids of the pages that the links in the bytes of the database point to, each one time, as
/// JSON with the hexadecimal digits of each id. Damaged bytes give the links before the damage.
pub(crate) fn linked_pages(mut bytes: &[u8]) -> String {
    let mut next = || {
        let (_gap, _len) = (read_number(&mut bytes)?, read_number(&mut bytes)?);
        let _marks_and_colours = read(&mut bytes, 3)?;
        let len = read_number(&mut bytes)?;
        read(&mut bytes, len)
    };
    let pages: BTreeSet<String> = std::iter::from_fn(&mut next)
        .filter_map(|link| page_of(str::from_utf8(link).ok()?))
        .map(|page| format!("\"{}\"", page.simple()))
        .collect();
    format!("[{}]", Vec::from_iter(pages).join(","))
}

/// Writes `number` as LEB128: 7 bits in each byte, and the high bit when more bytes come.
fn write_number(bytes: &mut Vec<u8>, mut number: usize) {
    while number >= 0x80 {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
}

/// Reads a LEB128 number from the start of `bytes`, and moves `bytes` past it.
fn read_number(bytes: &mut &[u8]) -> Option<usize> {
    let mut number = 0usize;
    for shift in (0..usize::BITS).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        number |= usize::from(byte & 0x7F).checked_shl(shift)?;
        if byte < 0x80 {
            return Some(number);
        }
    }
    None
}

/// Reads `len` bytes from the start of `bytes`, and moves `bytes` past them.
fn read<'a>(bytes: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
    let (taken, rest) = bytes.split_at_checked(len)?;
    *bytes = rest;
    Some(taken)
}

#[cfg(test)]
mod tests {
    use mind_editor::{Mark, Marks};

    use super::*;

    /// Random spans on a text with characters of 1 to 4 bytes go to bytes and back with no
    /// change, and `decode` refuses the bytes for a text that is too short.
    #[test]
    fn random_spans_go_to_bytes_and_back() {
        let text = "Plain é text 👍🏽 and a long line of code ".repeat(8);
        let boundaries: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let links = [None, Some(Arc::from("https://example.com/ü"))];
        let mut seed = 7u64;
        let mut below = |n: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..500 {
            let mut offsets: Vec<usize> = (0..below(12) * 2)
                .map(|_| boundaries[below(boundaries.len())])
                .collect();
            offsets.sort();
            let list = offsets.chunks(2).map(|pair| Span {
                range: pair[0]..pair[1],
                style: InlineStyle {
                    marks: Mark::ALL
                        .into_iter()
                        .filter(|_| below(2) == 0)
                        .fold(Marks::default(), Marks::with),
                    colour: Colour::ALL[below(10)],
                    highlight: Colour::ALL[below(10)],
                    link: links[below(2)].clone(),
                },
            });
            let spans = Spans::from_spans(list).unwrap();
            let bytes = encode(&spans);
            assert_eq!(bytes.is_empty(), spans.is_empty());
            assert_eq!(decode(&bytes, &text).as_ref(), Some(&spans));
            // Spans after the end of the text are damage.
            if !spans.is_empty() {
                assert_eq!(decode(&bytes, ""), None);
            }
        }
    }
}
