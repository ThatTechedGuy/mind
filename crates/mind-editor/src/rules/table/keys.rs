//! What: This file is responsible for the keys of a cell of a table. They are Tab, ⇧Tab, Enter, ↑
//! and ↓ at the edge of a cell, and ⌘A.
//! Why: a table moves as a spreadsheet does (decision 2 of Slice 5). Tab goes to the next cell,
//! and Enter to the cell below. Tab in the last cell and Enter in the last row add a row. The Mac
//! app and the iPhone app must follow the same rules.
//! How: each function gives `None` when the caret is not in a cell, thus the caller does the
//! key of a block. Else it gives the ops and the new place of the caret. A new row is one op,
//! thus one ⌘Z takes it back. ← and → need no rule here: `Document::text_block_after` and
//! `text_block_before` walk the cells in the order of reading.

use crate::{Block, BlockId, BlockKind, BlockSelection, Caret, Document, Op, Selection};

use super::{
    grid::{add_row, cell_in_next_row, row_of},
    table_of,
};

/// What ⌘A selects in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellSelectAll {
    /// All the text of the cell.
    Text(Selection),
    /// The whole table, as a block selection.
    Table(BlockSelection),
}

/// The table of cell `block`, or `None` when the block is not a cell.
fn table_of_cell(document: &Document, block: usize) -> Option<usize> {
    let kind = document.blocks()[block].kind();
    (kind == BlockKind::TableCell)
        .then(|| table_of(document, block))
        .flatten()
}

/// The caret at the end of the text of block `block`.
fn end_of(document: &Document, block: usize) -> Caret {
    Caret::new(block, document.blocks()[block].text().len())
}

/// The ops of Tab at `caret`, or of ⇧Tab when `back` is true, and the caret after them. Tab
/// goes to the end of the next cell, and in the last cell it adds a row and goes into its first
/// cell. ⇧Tab goes to the end of the cell before, and in the first cell nothing changes.
pub fn tab(document: &Document, caret: Caret, back: bool) -> Option<(Vec<Op>, Caret)> {
    let table = table_of_cell(document, caret.block)?;
    let cells = table..document.children_end(table);
    let next = match back {
        true => document.text_block_before(caret.block),
        false => document.text_block_after(caret.block),
    };
    Some(match next.filter(|cell| cells.contains(cell)) {
        Some(cell) => (Vec::new(), end_of(document, cell)),
        None if back => (Vec::new(), caret),
        None => {
            let (op, row) = add_row(document, table);
            (vec![op], Caret::new(row + 1, 0))
        }
    })
}

/// The ops of Enter at `caret`, and the caret after them. Enter goes to the end of the cell
/// below. In the last row, it adds a row and goes into the cell of the same column.
pub fn enter(document: &Document, caret: Caret) -> Option<(Vec<Op>, Caret)> {
    let table = table_of_cell(document, caret.block)?;
    Some(match cell_in_next_row(document, caret.block, true) {
        Some(cell) => (Vec::new(), end_of(document, cell)),
        None => {
            let column = caret.block - row_of(document, caret.block) - 1;
            let (op, row) = add_row(document, table);
            (vec![op], Caret::new(row + 1 + column, 0))
        }
    })
}

/// What ↓ does on the last line of cell `cell`, or ↑ on its first line when `down` is false:
/// the ops, and the block where the caret goes. It goes to the cell in the same column of the
/// next row. From the last row, it goes to the nearest block with text after the table. When
/// none is there, such as at the end of the page, an empty paragraph comes after the table,
/// thus the user can type below it. From the first row, it goes to the nearest block with text
/// before the table. `None` when the block is not a cell, or when no block is above the table.
pub fn line_target(document: &Document, cell: usize, down: bool) -> Option<(Vec<Op>, usize)> {
    let table = table_of_cell(document, cell)?;
    if let Some(next) = cell_in_next_row(document, cell, down) {
        return Some((Vec::new(), next));
    }
    if !down {
        return Some((Vec::new(), document.text_block_before(table)?));
    }
    let end = document.children_end(table);
    if let Some(after) = document.text_block_after(end - 1) {
        return Some((Vec::new(), after));
    }
    let blocks = document.blocks();
    let paragraph = Block::new(BlockId::new(), String::new())
        .with_kind(BlockKind::Paragraph, blocks[table].depth());
    let op = Op::InsertBlocks {
        after: Some(blocks[end - 1].id()),
        blocks: vec![paragraph],
    };
    Some((vec![op], end))
}

/// What ⌘A selects when the head of `selection` is in a cell: first all the text of the cell,
/// then, when it is all selected, the whole table. `None` when the head is not in a cell.
pub fn select_all(document: &Document, selection: Selection) -> Option<CellSelectAll> {
    let cell = selection.head.block;
    let table = table_of_cell(document, cell)?;
    let text = Selection::paragraph(cell, document);
    Some(match selection.ordered() == text.ordered() {
        true => CellSelectAll::Table(BlockSelection::block(table)),
        false => CellSelectAll::Text(text),
    })
}
