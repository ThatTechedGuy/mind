//! What: the selection, the text between two places in a document, which the next edit
//! replaces.
//! Why: the user selects text with the mouse and the keys, and the selection can go over many
//! blocks. Typed text, Backspace, and later cut and paste replace all of it.
//! How: an anchor, where the selection started, and a head, which moves. The head is the
//! caret. When the two are at the same place, the selection is empty. The removal of a
//! selection is a list of `Op` values, thus the note saves it as any other edit.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

use crate::{Caret, Document, Op};

/// The text between two places in a document. The anchor stays, and the head moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Selection {
    /// The place where the selection started.
    pub anchor: Caret,
    /// The place that moves, which is also the caret.
    pub head: Caret,
}

impl Selection {
    /// An empty selection at `caret`.
    pub fn caret(caret: Caret) -> Self {
        Self {
            anchor: caret,
            head: caret,
        }
    }

    /// True when the selection has no text.
    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }

    /// The first and the last place of the selection, in the order of the document.
    pub fn ordered(self) -> (Caret, Caret) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// The word or the spaces at `caret`, as a double-click selects them. At the end of a
    /// block, the last word.
    pub fn word(caret: Caret, document: &Document) -> Self {
        let text = document.blocks()[caret.block].text();
        let range = text
            .split_word_bound_indices()
            .map(|(start, word)| start..start + word.len())
            .find(|range| range.contains(&caret.offset) || range.end == text.len())
            .unwrap_or(0..0);
        Self {
            anchor: Caret::new(caret.block, range.start),
            head: Caret::new(caret.block, range.end),
        }
    }

    /// All the text of block `block`, as a triple-click selects it.
    pub fn paragraph(block: usize, document: &Document) -> Self {
        Self {
            anchor: Caret::new(block, 0),
            head: Caret::new(block, document.blocks()[block].text().len()),
        }
    }

    /// All the text of the document.
    pub fn all(document: &Document) -> Self {
        Self {
            anchor: Caret::default(),
            head: Caret::document_end(document),
        }
    }

    /// The byte range of the selection in block `block`, which has `len` bytes, or `None` when
    /// the selection is not in it.
    pub fn in_block(self, block: usize, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if self.is_empty() || block < start.block || block > end.block {
            return None;
        }
        let from = if block == start.block {
            start.offset
        } else {
            0
        };
        let to = if block == end.block { end.offset } else { len };
        Some(from..to)
    }

    /// The same text after `op`, which changed block `block`, such as when another view of
    /// the note made the change.
    pub fn after(self, op: &Op, block: usize) -> Self {
        Self {
            anchor: self.anchor.after(op, block),
            head: self.head.after(op, block),
        }
    }

    /// The ops that remove the selected text from `document`, in their order. After them, the
    /// first block of the selection has the text before the selection and the text after it.
    pub fn delete(self, document: &Document) -> Vec<Op> {
        let (start, end) = self.ordered();
        let blocks = document.blocks();
        let mut ops = Vec::new();
        let mut delete = |block: usize, range: Range<usize>| {
            let text = &blocks[block].text()[range.clone()];
            if !text.is_empty() {
                ops.push(Op::DeleteText {
                    block: blocks[block].id(),
                    at: range.start,
                    text: text.to_owned(),
                });
            }
        };
        if start.block == end.block {
            delete(start.block, start.offset..end.offset);
            return ops;
        }
        delete(start.block, start.offset..blocks[start.block].text().len());
        for (block, middle) in blocks
            .iter()
            .enumerate()
            .take(end.block)
            .skip(start.block + 1)
        {
            delete(block, 0..middle.text().len());
        }
        delete(end.block, 0..end.offset);
        // Each join puts the next block, which is now empty or has only the text after the
        // selection, at the end of the first block.
        for block in start.block + 1..=end.block {
            ops.push(Op::JoinBlocks {
                block: blocks[start.block].id(),
                at: start.offset,
                second: blocks[block].id(),
            });
        }
        ops
    }
}
