//! What: This file is responsible for a paste of text with tabs into a table. It makes the ops that
//! put each cell of the text into a cell of the table, and that add the rows and the columns
//! that the text needs.
//! Why: the user pastes cells from a spreadsheet or from another table (decision 5 of Slice 5).
//! A paste is one user action, thus it must be one undo group and one save, also when it makes
//! the table larger.
//! How: `tsv::parse` gives the rows of cells. They go from the cell of the caret, or from the top
//! left cell of a range of cells. At a caret, only text with a tab is cells. A cell that changes
//! gets a `DeleteText` and an `InsertText` op. One `InsertBlocks` op adds the new rows with their
//! text, then one `InsertColumn` op for each new column adds its cells with their text, and one
//! `SetKinds` op gives the new columns their widths. Each row keeps the same number of cells. The
//! ops find their blocks by id, thus their order is free. The selection after the paste holds the
//! pasted cells.

use crate::{Block, BlockId, BlockKind, Caret, Document, Op, Selection, Spans, Table};

use super::{columns::widths, grid::row_of, range::CellRange, table_of, tsv};

/// The ops of a paste of `text` at `selection` in a table, and the selection after them. `None`
/// when the selection is not in a cell, or when the selection is not a range of cells and
/// `text` is one cell or has no tab: then the text goes into the cell as text, on one line.
/// Thus lines from another app stay in one cell, as in step 5.1.
pub fn paste(
    document: &Document,
    selection: Selection,
    text: &str,
) -> Option<(Vec<Op>, Selection)> {
    let blocks = document.blocks();
    let range = CellRange::of(document, selection);
    let grid = tsv::parse(text);
    let start = match range {
        Some(range) => range.rows.0 + 1 + range.columns.0,
        None => {
            let block = selection.head.block;
            let one_cell = grid.len() == 1 && grid[0].len() == 1;
            if one_cell
                || !text.contains('\t')
                || selection.anchor.block != block
                || !blocks[block].kind().is_cell()
            {
                return None;
            }
            block
        }
    };
    let table = table_of(document, start)?;
    let row = row_of(document, start);
    let (column, columns) = (start - row - 1, document.children_end(row) - row - 1);
    let (height, width) = (grid.len(), grid[0].len());
    let end = document.children_end(table);
    // The walk stops at the end of the table: `successors` finds the next row before it gives one.
    let rows: Vec<_> = std::iter::successors(Some(row), |&row| {
        Some(document.children_end(row)).filter(|&next| next < end)
    })
    .take(height)
    .collect();
    let new_columns = (column + width).saturating_sub(columns);
    let depth = blocks[row].depth();

    // The cells that the table has.
    let mut ops = Vec::new();
    for (texts, &row) in grid.iter().zip(&rows) {
        for (offset, text) in texts.iter().enumerate().take(columns - column) {
            ops.extend(set_text(&blocks[row + 1 + column + offset], text));
        }
    }
    // The new rows, with as many cells as the rows of today.
    let text_at = |line: usize, column_of_table: usize| -> String {
        let at = column_of_table.checked_sub(column);
        let cell = at.and_then(|at| grid.get(line)?.get(at));
        cell.cloned().unwrap_or_default()
    };
    if height > rows.len() {
        let new = (rows.len()..height).flat_map(|line| {
            let cells = (0..columns).map(move |at| cell(text_at(line, at), depth + 1));
            std::iter::once(
                Block::new(BlockId::new(), String::new()).with_kind(BlockKind::TableRow, depth),
            )
            .chain(cells)
            .collect::<Vec<_>>()
        });
        ops.push(Op::InsertBlocks {
            after: Some(blocks[end - 1].id()),
            blocks: new.collect(),
        });
    }
    // The new columns, with a cell in each row of the table, also in the new rows.
    let above = (row - table - 1) / (columns + 1);
    let all_rows = (end - table - 1) / (columns + 1) + height.saturating_sub(rows.len());
    for at in columns..columns + new_columns {
        let cells = (0..all_rows)
            .map(|line| {
                let text = line
                    .checked_sub(above)
                    .map_or(String::new(), |line| text_at(line, at));
                cell(text, depth + 1)
            })
            .collect();
        ops.push(Op::InsertColumn {
            table: blocks[table].id(),
            at,
            cells,
        });
    }
    if new_columns > 0 {
        ops.extend(widths(document, table, |widths| {
            let at = columns.min(widths.len());
            widths.splice(at..at, std::iter::repeat_n(Table::NEW_WIDTH, new_columns));
        }));
    }

    // The index of the cell at `line` and `offset` of the paste, after the ops. Each row of the
    // table then has `columns + new_columns` cells.
    let size = columns + new_columns + 1;
    let place =
        |line: usize, offset: usize| table + 1 + (above + line) * size + 1 + column + offset;
    let first = Caret::new(place(0, 0), 0);
    let selection = match (height, width) {
        (1, 1) => Selection::caret(Caret::new(first.block, grid[0][0].len())),
        _ => Selection {
            anchor: first,
            head: Caret::new(place(height - 1, width - 1), 0),
        },
    };
    Some((ops, selection))
}

/// A new cell at `depth` with the plain text `text`.
fn cell(text: String, depth: u8) -> Block {
    Block::new(BlockId::new(), text).with_kind(BlockKind::CELL, depth)
}

/// The ops that give cell `cell` the plain text `text`. No op when it already has that text.
fn set_text(cell: &Block, text: &str) -> Vec<Op> {
    if cell.text() == text {
        return Vec::new();
    }
    let old = cell.text();
    let delete = (!old.is_empty()).then(|| Op::DeleteText {
        block: cell.id(),
        at: 0,
        text: old.to_owned(),
        spans: cell.spans().slice(0..old.len()),
    });
    let insert = (!text.is_empty()).then(|| Op::InsertText {
        block: cell.id(),
        at: 0,
        text: text.to_owned(),
        spans: Spans::default(),
    });
    delete.into_iter().chain(insert).collect()
}
