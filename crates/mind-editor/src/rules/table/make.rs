//! What: This file is responsible for a new table. It makes the ops of a table with 2 columns and
//! 3 rows, as `/table` in the slash menu does. It also makes the new rows and the new cells that
//! the other rules of a table add.
//! Why: the Mac app and the iPhone app must make the same table (decision 6 of Slice 5). The new
//! table is ops of today, thus undo, the save, and the other views of the note need no change.
//! How: a table block, then each row as a table row one level deeper, then its cells one more
//! level deeper. An empty block with no children becomes the table. Else the table comes after
//! the block and its children, thus they keep their text. The caret goes into the first cell.

use std::ops::Range;

use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Table};

/// The number of columns of a new table.
const COLUMNS: usize = 2;

/// The number of rows of a new table.
const ROWS: usize = 3;

/// A new cell at `depth` with the plain text `text`.
pub(super) fn cell(text: String, depth: u8) -> Block {
    Block::new(BlockId::new(), text).with_kind(BlockKind::CELL, depth)
}

/// `count` empty rows of a table with `columns` cells, at `depth`: each row, then its cells one
/// level deeper.
pub(super) fn rows(count: usize, columns: usize, depth: u8) -> Vec<Block> {
    (0..count)
        .flat_map(|_| {
            let row =
                Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, depth);
            std::iter::once(row).chain((0..columns).map(|_| cell(String::new(), depth + 1)))
        })
        .collect()
}

/// The ops that remove the typed text in the byte range `typed` of block `index`, such as
/// "/table" from the slash menu, and make a new table, and the caret in its first cell. A block
/// with no other text and no children becomes the table. Else the table comes after the block
/// and its children.
pub fn make(document: &Document, index: usize, typed: Range<usize>) -> (Vec<Op>, Caret) {
    let block = &document.blocks()[index];
    let (kind, depth) = (block.kind(), block.depth());
    let table = BlockKind::Table(Table::NEW);
    let mut ops = Vec::new();
    if !typed.is_empty() {
        ops.push(Op::DeleteText {
            block: block.id(),
            at: typed.start,
            text: block.text()[typed.clone()].to_owned(),
            spans: block.spans().slice(typed.clone()),
        });
    }
    let end = document.children_end(index);
    let mut blocks = rows(ROWS, COLUMNS, depth + 1);
    let (after, first_row) = match block.text().len() == typed.len() && end == index + 1 {
        true => {
            ops.push(Op::SetKinds {
                block: block.id(),
                from: vec![kind],
                to: vec![table],
            });
            (block.id(), index + 1)
        }
        false => {
            blocks.insert(
                0,
                Block::new(BlockId::new(), String::new()).with_kind(table, depth),
            );
            (document.blocks()[end - 1].id(), end + 1)
        }
    };
    ops.push(Op::InsertBlocks {
        after: Some(after),
        blocks,
    });
    (ops, Caret::new(first_row + 1, 0))
}
