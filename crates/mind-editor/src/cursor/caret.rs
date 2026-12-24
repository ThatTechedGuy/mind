//! What: This file is responsible for the caret, the place in a document where typed text goes. It
//! also moves the caret by character, by word, and to the start or the end of the document.
//! Why: the arrow keys move the caret as in TextEdit and Notion. A character that a person
//! sees, such as an emoji with a skin tone or a letter with a separate accent, can be many
//! `char` values, and the caret must not go into it.
//! How: a block index and a byte offset in the text of that block. A move by one character
//! goes to the next grapheme boundary of Unicode, and a move by one word to the next word
//! boundary. At the edge of a block, a move goes on into the next block that holds text and
//! shows, thus it goes past a divider and past the children of a closed toggle. The moves by line need the layout of the text on the screen, thus
//! the view does them.

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation as _};

use crate::{BlockKind, Document, Op};

/// A place in a document: the index of a block and a byte offset in its text, at a character
/// boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Caret {
    /// The index of the block in the document.
    pub block: usize,
    /// The byte offset in the text of the block.
    pub offset: usize,
}

impl Caret {
    /// Makes a caret in block `block` at byte `offset`.
    pub fn new(block: usize, offset: usize) -> Self {
        Self { block, offset }
    }

    /// The caret one character to the left. At the start of a block, the end of the block
    /// before it.
    pub fn left(self, document: &Document) -> Self {
        if self.offset == 0 {
            return self.previous_block_end(document);
        }
        let text = text(document, self.block);
        let mut cursor = GraphemeCursor::new(self.offset, text.len(), true);
        // The cursor has all the text, thus it does not ask for more.
        let offset = cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0);
        Self::new(self.block, offset)
    }

    /// The caret one character to the right. At the end of a block, the start of the block
    /// after it.
    pub fn right(self, document: &Document) -> Self {
        let text = text(document, self.block);
        if self.offset == text.len() {
            return self.next_block_start(document);
        }
        let mut cursor = GraphemeCursor::new(self.offset, text.len(), true);
        let offset = cursor.next_boundary(text, 0).ok().flatten();
        Self::new(self.block, offset.unwrap_or(text.len()))
    }

    /// The caret at the start of the word on its left, as ⌥← does. At the start of a block, it
    /// goes into the block before it.
    pub fn word_left(self, document: &Document) -> Self {
        let caret = if self.offset == 0 {
            self.previous_block_end(document)
        } else {
            self
        };
        let text = text(document, caret.block);
        let start = words(text)
            .map(|(start, _)| start)
            .take_while(|&start| start < caret.offset)
            .last();
        Self::new(caret.block, start.unwrap_or(0))
    }

    /// The caret at the end of the word on its right, as ⌥→ does. At the end of a block, it
    /// goes into the block after it.
    pub fn word_right(self, document: &Document) -> Self {
        let caret = if self.offset == text(document, self.block).len() {
            self.next_block_start(document)
        } else {
            self
        };
        let text = text(document, caret.block);
        let end = words(text)
            .map(|(start, word)| start + word.len())
            .find(|&end| end > caret.offset);
        Self::new(caret.block, end.unwrap_or(text.len()))
    }

    /// The caret at the end of the change of `op`, which changed block `block`, as an undo
    /// puts it: after inserted text, at removed text or a join, at the start of the new
    /// block of a split, at the start of the first block of a change of kinds or styles, of an indent,
    /// of new blocks, or of moved blocks, at the start of the block before removed blocks, and at
    /// the start of the new or the moved cell of the first row for a new or a moved column, and at
    /// the start of the first
    /// cell of the first row for a new order of the rows. When that block
    /// is hidden, the caret goes to the start of the closed toggle that hides it, but a cell of a
    /// row that shows keeps it. When that
    /// block is a divider, the caret goes to the start of the nearest block with text, after
    /// it or else before it. `document` is the document after the op.
    pub fn end_of(op: &Op, block: usize, document: &Document) -> Self {
        let caret = match op {
            Op::InsertText { at, text, .. } => Self::new(block, at + text.len()),
            Op::DeleteText { at, .. } | Op::JoinBlocks { at, .. } => Self::new(block, *at),
            Op::SplitBlock { .. } => Self::new(block + 1, 0),
            Op::SetKinds { .. }
            | Op::SetStyles { .. }
            | Op::Indent { .. }
            | Op::InsertBlocks { .. }
            | Op::MoveBlocks { .. }
            | Op::RemoveColumn { .. } => Self::new(block, 0),
            Op::RemoveBlocks { .. } => Self::new(block.saturating_sub(1), 0),
            // The new cell of the first row: after the table block, the row, and `at` cells.
            Op::InsertColumn { at, .. } => Self::new(block + 2 + at, 0),
            // The moved cell of the first row.
            Op::MoveColumn { to, .. } => Self::new(block + 2 + to, 0),
            // The first cell of the first row: after the table block and the row.
            Op::ReorderChildren { .. } => Self::new(block + 2, 0),
        };
        let shown = document.shown_block(caret.block);
        // A row of a table that shows draws its cells, thus a cell keeps the caret.
        let in_row = document.blocks()[shown].kind() == BlockKind::TableRow;
        let caret = match shown == caret.block || in_row {
            true => caret,
            false => Self::new(shown, 0),
        };
        if document.blocks()[caret.block].kind().has_text() {
            return caret;
        }
        let text_block = document
            .text_block_after(caret.block)
            .or_else(|| document.text_block_before(caret.block));
        Self::new(text_block.unwrap_or(caret.block), 0)
    }

    /// The same place in the text after `op`, which changed block `block`, such as when
    /// another view of the note made the change. Text that comes before the caret on its line
    /// moves it. `document` is the document after the op.
    pub fn after(self, op: &Op, block: usize, document: &Document) -> Self {
        let Self {
            block: at_block,
            offset,
        } = self;
        match op {
            Op::InsertText { at, text, .. } if at_block == block && offset > *at => {
                Self::new(block, offset + text.len())
            }
            Op::DeleteText { at, text, .. } if at_block == block && offset > *at => {
                Self::new(block, offset.saturating_sub(text.len()).max(*at))
            }
            Op::SplitBlock { at, .. } if at_block == block && offset > *at => {
                Self::new(block + 1, offset - at)
            }
            Op::SplitBlock { .. } if at_block > block => Self::new(at_block + 1, offset),
            Op::JoinBlocks { at, .. } if at_block == block + 1 => Self::new(block, at + offset),
            Op::JoinBlocks { .. } if at_block > block + 1 => Self::new(at_block - 1, offset),
            Op::InsertBlocks { blocks, .. } if at_block >= block => {
                Self::new(at_block + blocks.len(), offset)
            }
            Op::RemoveBlocks { blocks, .. } if at_block >= block + blocks.len() => {
                Self::new(at_block - blocks.len(), offset)
            }
            // The block of the caret went: the caret goes to the block before.
            Op::RemoveBlocks { .. } if at_block >= block => {
                Self::near(block.saturating_sub(1), document)
            }
            // A caret in a moved block goes with it. The blocks between the old and the new
            // place move by the number of moved blocks.
            Op::MoveBlocks { from, count, .. } => {
                let old = document.index_before_move(*from, block, *count);
                let rest = match at_block {
                    at if at < old => at,
                    at if at >= old + count => at - count,
                    at => return Self::new(block + at - old, offset),
                };
                Self::new(if rest < block { rest } else { rest + count }, offset)
            }
            // A caret in a cell that went goes to the start of the cell that has its column now.
            Op::InsertColumn { at, cells, .. } | Op::RemoveColumn { at, cells, .. } => {
                let insert = matches!(op, Op::InsertColumn { .. });
                let change = (*at, cells.len(), insert);
                match document.index_after_column(block, change, at_block) {
                    Ok(at_block) => Self::new(at_block, offset),
                    Err(cell) => Self::new(cell, 0),
                }
            }
            // A caret in a cell that moved goes with it.
            Op::MoveColumn { from, to, .. } => Self::new(
                document.index_after_column_move(block, (*from, *to), at_block),
                offset,
            ),
            // A caret in a row that moved goes with it.
            Op::ReorderChildren { order, .. } => {
                Self::new(document.index_after_reorder(block, order, at_block), offset)
            }
            _ => self,
        }
    }

    /// The same place in the text after `ops`, which `merge::turn` made and which turned `before` into
    /// `document`. A caret in a block that went, or that shows no text now, goes to the
    /// start of the block before: see `near`.
    pub fn after_turn(self, before: &Document, ops: &[Op], document: &Document) -> Self {
        let blocks = before.blocks()[..=self.block].iter().rev();
        let stays = blocks.map(|old| document.index_of(old.id()).map(|index| (old.id(), index)));
        let Some((id, block)) = stays.flatten().next() else {
            return Self::document_start(document);
        };
        let old = &before.blocks()[self.block];
        let hides = old.kind().has_text() && !document.blocks()[block].kind().has_text();
        if id != old.id() || hides {
            return Self::near(block, document);
        }
        let of_block = ops.iter().filter(|op| op.block() == id);
        let caret = of_block.fold(Self::new(block, self.offset), |caret, op| match op {
            Op::InsertText { .. } | Op::DeleteText { .. } => caret.after(op, block, document),
            _ => caret,
        });
        // The block can come again with another text: see `turn`.
        let offset = text(document, block).floor_char_boundary(caret.offset);
        Self::new(block, offset)
    }

    /// The caret at the start of block `block`, or of the nearest block with text before it or else after it.
    /// A row of a table and a divider show no text, thus typed text would be lost there. A second view gets
    /// its ops after all of them ran, thus the document can be shorter than after one op.
    fn near(block: usize, document: &Document) -> Self {
        let block = block.min(document.blocks().len().saturating_sub(1));
        let near = document
            .text_block_before(block + 1)
            .or_else(|| document.text_block_after(block));
        Self::new(near.unwrap_or(block), 0)
    }

    /// The caret at the start of the first block that holds text.
    pub fn document_start(document: &Document) -> Self {
        let block = match document.blocks().first() {
            Some(first) if !first.kind().has_text() => document.text_block_after(0),
            _ => None,
        };
        Self::new(block.unwrap_or(0), 0)
    }

    /// The caret at the end of the last block that holds text and shows.
    pub fn document_end(document: &Document) -> Self {
        let len = document.blocks().len();
        let block = document
            .text_block_before(len)
            .unwrap_or(len.saturating_sub(1));
        Self::new(block, text(document, block).len())
    }

    /// The end of the text block before this one, or this caret in the first text block.
    fn previous_block_end(self, document: &Document) -> Self {
        match document.text_block_before(self.block) {
            Some(block) => Self::new(block, text(document, block).len()),
            None => self,
        }
    }

    /// The start of the text block after this one, or this caret in the last text block.
    fn next_block_start(self, document: &Document) -> Self {
        match document.text_block_after(self.block) {
            Some(block) => Self::new(block, 0),
            None => self,
        }
    }
}

/// The text of block `block`.
fn text(document: &Document, block: usize) -> &str {
    document.blocks()[block].text()
}

/// The words of `text` with their byte offsets. A word has at least one letter or digit, thus
/// spaces and punctuation are not words.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_word_bound_indices()
        .filter(|(_, word)| word.chars().any(char::is_alphanumeric))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::Caret;
    use crate::{Block, BlockId, Document};

    #[test]
    fn caret_moves_keep_whole_characters_and_cross_blocks() {
        // "é" in block 2 is "e" and a separate accent: two `char` values, one character.
        let document = Document::new(
            ["Café 👍🏽 ok", "", "e\u{301}x, y"]
                .iter()
                .enumerate()
                .map(|(id, text)| {
                    Block::new(
                        BlockId::from_uuid(Uuid::from_u128(id as u128)),
                        (*text).to_owned(),
                    )
                })
                .collect(),
        );
        // Bytes in block 0: "Café" 0..5, " " 5, "👍🏽" 6..14, " " 14, "ok" 15..17.
        // A case: its name, the move, the caret before, and the caret after.
        type Case = (
            &'static str,
            fn(Caret, &Document) -> Caret,
            (usize, usize),
            (usize, usize),
        );
        let cases: &[Case] = &[
            ("left over an emoji", Caret::left, (0, 14), (0, 6)),
            ("left over é", Caret::left, (0, 5), (0, 3)),
            ("left at the start of a block", Caret::left, (1, 0), (0, 17)),
            (
                "left at the start of the document",
                Caret::left,
                (0, 0),
                (0, 0),
            ),
            ("right over an emoji", Caret::right, (0, 6), (0, 14)),
            ("right over a separate accent", Caret::right, (2, 0), (2, 3)),
            ("right at the end of a block", Caret::right, (0, 17), (1, 0)),
            (
                "right at the end of the document",
                Caret::right,
                (2, 7),
                (2, 7),
            ),
            ("word left in a word", Caret::word_left, (0, 3), (0, 0)),
            ("word left over an emoji", Caret::word_left, (0, 15), (0, 0)),
            (
                "word left at a block start",
                Caret::word_left,
                (2, 0),
                (1, 0),
            ),
            (
                "word left into the text before",
                Caret::word_left,
                (1, 0),
                (0, 15),
            ),
            (
                "word right to the end of a word",
                Caret::word_right,
                (0, 0),
                (0, 5),
            ),
            (
                "word right over an emoji",
                Caret::word_right,
                (0, 5),
                (0, 17),
            ),
            ("word right over a comma", Caret::word_right, (2, 4), (2, 7)),
            (
                "word right at a block end",
                Caret::word_right,
                (0, 17),
                (1, 0),
            ),
        ];
        for (name, step, from, to) in cases {
            let moved = step(Caret::new(from.0, from.1), &document);
            assert_eq!((moved.block, moved.offset), *to, "{name}");
        }
        assert_eq!(Caret::document_end(&document), Caret::new(2, 7));
    }
}
