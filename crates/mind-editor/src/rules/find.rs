//! What: This file is responsible for the text that ⌘F finds in a page.
//! Why: the search must also find the text of the blocks that a closed toggle or a tab hides, and
//! must be fast in a page of 10,000 blocks, because it runs at each key. The iPhone app gets the
//! same matches.
//! How: one pass over the blocks that show text when nothing hides them. Capital and small letters
//! are the same. Text with only ASCII letters, which is most text, is compared byte by byte. The
//! matches are in the order of the page, and two matches never overlap.

use std::ops::Range;

use crate::Document;

/// One place with the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The index of the block.
    pub block: usize,
    /// The bytes of the text of the block.
    pub range: Range<usize>,
}

/// Each place in `document` that has `text`. An empty `text` has no places. The page of an HTML
/// artifact is not text, thus only its code is searched, while it shows.
pub fn find(document: &Document, text: &str) -> Vec<Match> {
    let mut found = Vec::new();
    let letters: Vec<char> = text.chars().map(small).collect();
    if letters.is_empty() {
        return found;
    }
    for (index, block) in document.blocks().iter().enumerate() {
        if !block.kind().has_text() {
            continue;
        }
        let ascii = text.is_ascii() && block.text().is_ascii();
        let mut at = 0;
        while let Some(range) = match ascii {
            true => next_ascii(block.text(), text, at),
            false => next(block.text(), &letters, at),
        } {
            at = range.end;
            found.push(Match {
                block: index,
                range,
            });
        }
    }
    found
}

/// The next place of `find` in `text` from byte `from`. Both have only ASCII letters.
fn next_ascii(text: &str, find: &str, from: usize) -> Option<Range<usize>> {
    let (bytes, find) = (&text.as_bytes()[from..], find.as_bytes());
    let first = find[0].to_ascii_lowercase();
    let at = bytes.windows(find.len()).position(|part| {
        part[0].to_ascii_lowercase() == first && part.eq_ignore_ascii_case(find)
    })?;
    Some(from + at..from + at + find.len())
}

/// The next place of the small letters `find` in `text` from byte `from`.
fn next(text: &str, find: &[char], from: usize) -> Option<Range<usize>> {
    text[from..].char_indices().find_map(|(at, _)| {
        let start = from + at;
        let mut rest = find;
        for (offset, letter) in text[start..].char_indices() {
            rest = rest.strip_prefix(&[small(letter)])?;
            if rest.is_empty() {
                return Some(start..start + offset + letter.len_utf8());
            }
        }
        None
    })
}

/// The small letter of `letter`. "İ" gives "i" with no second dot, and the "ς" at the end of a word
/// gives "σ", because the user types them so.
fn small(letter: char) -> char {
    match letter.to_lowercase().next() {
        Some('ς') => 'σ',
        small => small.unwrap_or(letter),
    }
}

#[cfg(test)]
mod tests {
    use super::find;
    use crate::{Artifact, Block, BlockId, BlockKind, Document};

    #[test]
    fn finds_each_place_with_no_difference_of_case() {
        let text = |text: &str| Block::new(BlockId::new(), text.to_owned());
        let page = BlockKind::Artifact(Artifact {
            page: true,
            ..Artifact::NEW
        });
        let document = Document::new(vec![
            text("Banana ANA ana"),
            text("ÉTÉ été İx 👍🏽été ΟΔΟΣ οδος"),
            text("ana").with_kind(BlockKind::Divider, 0),
            text("<ana>").with_kind(page, 0),
            text("ana").with_kind(BlockKind::Toggle { open: false }, 0),
            text("hidden ana").with_kind(BlockKind::Paragraph, 1),
        ]);
        let places = |typed: &str| -> Vec<(usize, String)> {
            let found = find(&document, typed);
            let part =
                |m: &super::Match| document.blocks()[m.block].text()[m.range.clone()].to_owned();
            found.iter().map(|m| (m.block, part(m))).collect()
        };
        // "Banana" has one match, because two matches do not overlap.
        let want = [(0, "ana"), (0, "ANA"), (0, "ana"), (4, "ana"), (5, "ana")];
        assert_eq!(
            places("ana"),
            want.map(|(block, text)| (block, text.to_owned()))
        );
        assert_eq!(places("Été").len(), 3);
        assert_eq!(places("x 👍"), [(1, "x 👍".to_owned())]);
        assert_eq!(places("ix"), [(1, "İx".to_owned())]);
        assert_eq!(places("οδοσ").len(), 2);
        assert_eq!(places("ana x"), []);
        assert_eq!(places(""), []);
    }
}
