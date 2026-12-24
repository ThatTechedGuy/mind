//! What: This file is responsible for the selection. The selection is the text between two places
//! in a document. The next edit replaces it.
//! Why: the user selects text with the mouse and the keys, and the selection can go over many
//! blocks. Typed text, Backspace, cut, and paste replace all of it, and copy reads it.
//! How: an anchor, where the selection started, and a head, which moves. The head is the
//! caret. When the two are at the same place, the selection is empty. The removal of a
//! selection, and a paste, are lists of `Op` values, thus the note saves them as any other
//! edit. A paste makes a new block for each line, but code and a cell of a table keep the text
//! in their block. A selection over many blocks that touches a table removes nothing, because
//! a join of a cell would break the table.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

use crate::{BlockId, BlockKind, Caret, Document, Op, Spans};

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
            anchor: Caret::document_start(document),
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
    /// the note made the change. `document` is the document after the op.
    pub fn after(self, op: &Op, block: usize, document: &Document) -> Self {
        Self {
            anchor: self.anchor.after(op, block, document),
            head: self.head.after(op, block, document),
        }
    }

    /// The same text after `ops`, which turned `before` into `document`: see `Caret::after_turn`. When the
    /// block of one end went, only the caret stays: the next Delete must not remove a text or a column that the
    /// user did not select.
    pub fn after_turn(self, before: &Document, ops: &[Op], document: &Document) -> Self {
        let head = self.head.after_turn(before, ops, document);
        let stays = |end: Caret| document.index_of(before.blocks()[end.block].id()).is_some();
        if !stays(self.anchor) || !stays(self.head) {
            return Self::caret(head);
        }
        Self {
            anchor: self.anchor.after_turn(before, ops, document),
            head,
        }
    }

    /// The ops that remove the selected text from `document`, in their order. After them, the
    /// first block of the selection has the text before the selection and the text after it,
    /// and the blocks after the selection obey the rules of the depth. `None` when the selection
    /// goes over more than one block and one of them is a part of a table: a join would break
    /// the table, thus the edit does nothing.
    pub fn delete(self, document: &Document) -> Option<Vec<Op>> {
        let (start, end) = self.ordered();
        let blocks = document.blocks();
        let joins_table = blocks[start.block..=end.block]
            .iter()
            .any(|block| block.kind().is_table());
        if start.block != end.block && joins_table {
            return None;
        }
        let mut ops = Vec::new();
        let mut delete = |block: usize, range: Range<usize>| {
            let text = &blocks[block].text()[range.clone()];
            if !text.is_empty() {
                ops.push(Op::DeleteText {
                    block: blocks[block].id(),
                    at: range.start,
                    text: text.to_owned(),
                    spans: blocks[block].spans().slice(range),
                });
            }
        };
        if start.block == end.block {
            delete(start.block, start.offset..end.offset);
            return Some(ops);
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
                kind: blocks[block].kind(),
                depth: blocks[block].depth(),
            });
        }
        // The blocks after the selection now follow the first block, and they can be more than
        // one level deeper than it. A run of siblings with their children goes up as far as the
        // rules need, all by the same amount, thus siblings stay siblings and a table keeps its
        // rows. The run ends at a block less deep than its first block. The first run that
        // already obeys the rules ends the loop, because the blocks after it obeyed them before.
        let mut before = blocks[start.block].depth();
        let mut at = end.block + 1;
        while let Some(block) = blocks.get(at) {
            let up = block.depth().saturating_sub(before.saturating_add(1));
            if up == 0 {
                break;
            }
            let run_end = blocks[at + 1..]
                .iter()
                .position(|after| after.depth() < block.depth())
                .map_or(blocks.len(), |run| at + 1 + run);
            ops.push(Op::Indent {
                block: block.id(),
                count: run_end - at,
                by: -i8::try_from(up).expect("a depth fits in an i8"),
            });
            before = blocks[run_end - 1].depth() - up;
            at = run_end;
        }
        Some(ops)
    }

    /// The selected text as plain text, as copy puts it on the clipboard: the text of each
    /// block, with a line break between two blocks.
    pub fn text(self, document: &Document) -> String {
        let (start, end) = self.ordered();
        let blocks = &document.blocks()[start.block..=end.block];
        let texts: Vec<_> = (start.block..)
            .zip(blocks)
            .map(|(index, block)| {
                let text = block.text();
                &text[self.in_block(index, text.len()).unwrap_or(0..0)]
            })
            .collect();
        texts.join("\n")
    }

    /// The ops that replace the selected text with `text`, as paste does, and the caret after
    /// the pasted text. Each line of `text` after the first starts a new paragraph at the
    /// depth of the first block, because the clipboard has plain text only. Thus the pasted text
    /// is also plain. In code, such as a code block, all the lines stay in the block. In a cell
    /// of a table, the lines become one line with a space between them, thus the table stays
    /// whole. `None` when `delete` refuses the selection.
    pub fn paste(self, text: &str, document: &Document) -> Option<(Vec<Op>, Caret)> {
        let mut ops = self.delete(document)?;
        // The removal keeps the first block and the text before the selection.
        let mut caret = self.ordered().0;
        let first = &document.blocks()[caret.block];
        let (mut block, depth) = (first.id(), first.depth());
        // Code and a cell keep the text in their block.
        let kind = first.kind();
        let one_block = if kind.is_code() {
            Some(text.replace("\r\n", "\n"))
        } else if kind.is_cell() {
            Some(text.lines().collect::<Vec<_>>().join(" "))
        } else {
            None
        };
        if let Some(text) = one_block {
            if !text.is_empty() {
                ops.push(Op::InsertText {
                    block,
                    at: caret.offset,
                    text: text.clone(),
                    spans: Spans::default(),
                });
                caret.offset += text.len();
            }
            return Some((ops, caret));
        }
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                let new = BlockId::new();
                ops.push(Op::SplitBlock {
                    block,
                    at: caret.offset,
                    new,
                    kind: BlockKind::Paragraph,
                    depth,
                });
                block = new;
                caret = Caret::new(caret.block + 1, 0);
            }
            // Windows ends a line with "\r\n".
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !line.is_empty() {
                ops.push(Op::InsertText {
                    block,
                    at: caret.offset,
                    text: line.to_owned(),
                    spans: Spans::default(),
                });
                caret.offset += line.len();
            }
        }
        Some((ops, caret))
    }
}
