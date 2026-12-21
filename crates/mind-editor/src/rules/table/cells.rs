//! What: This file is responsible for the actions on many cells of a table. It gives the text of a
//! range of cells for copy, and it makes the ops that clear cells and that give cells a fill.
//! Why: the user copies, clears, and fills a range of cells, a row, or a column in one action
//! (step 5.5 of Slice 5). The Mac app and the iPhone app must make the same text and ops.
//! How: copy writes the cells with `tsv::write`. A clear is one `DeleteText` op for each cell
//! with text. A fill is one `SetKinds` op from the first cell to the last cell, thus one ⌘Z
//! takes it back, and the save writes only the cells whose fill changed. Each function gets the
//! cells in the order of the page.

use crate::{Block, BlockKind, Colour, Document, Op, Selection};

use super::{range::CellRange, tsv};

/// The text of the range of cells of `selection` for the clipboard, as text with tabs. `None`
/// when the selection is not a range of cells.
pub fn copy(document: &Document, selection: Selection) -> Option<String> {
    let range = CellRange::of(document, selection)?;
    let blocks = document.blocks();
    let rows = range
        .rows(document)
        .map(|cells| blocks[cells].iter().map(Block::text));
    Some(tsv::write(rows))
}

/// The ops that remove the text of `cells`. An empty cell gets no op.
pub fn clear(document: &Document, cells: impl IntoIterator<Item = usize>) -> Vec<Op> {
    let blocks = document.blocks();
    cells
        .into_iter()
        .map(|cell| &blocks[cell])
        .filter(|cell| !cell.text().is_empty())
        .map(|cell| Op::DeleteText {
            block: cell.id(),
            at: 0,
            text: cell.text().to_owned(),
            spans: cell.spans().slice(0..cell.text().len()),
        })
        .collect()
}

/// The op that gives `cells`, in the order of the page, the fill `fill`. `Colour::Default`
/// removes the fill. `None` when no fill changes.
pub fn fill(document: &Document, cells: &[usize], fill: Colour) -> Option<Op> {
    let (&first, &last) = (cells.first()?, cells.last()?);
    let blocks = &document.blocks()[first..=last];
    let from: Vec<_> = blocks.iter().map(Block::kind).collect();
    let mut to = from.clone();
    for &cell in cells {
        to[cell - first] = BlockKind::TableCell { fill };
    }
    (from != to).then(|| Op::SetKinds {
        block: blocks[0].id(),
        from,
        to,
    })
}
