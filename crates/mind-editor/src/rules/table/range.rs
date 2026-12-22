//! What: This file is responsible for a range of cells of a table. It finds the rectangle of cells
//! that a selection holds, and it moves the head of the selection by one cell, as ⇧ with an
//! arrow does. It also gives the selection of whole rows or whole columns.
//! Why: the user selects cells with a drag, ⇧-click, ⇧ with the arrows, or a handle (step 5.5
//! of Slice 5). Then copy, Delete, a fill, and ⌘B change each cell of the rectangle. The Mac app
//! and the iPhone app must find the same cells.
//! How: a range of cells is a text `Selection` whose anchor and head are in two cells of one
//! table. Thus a drag and the moves of the head need no new state, and `Selection::after` keeps
//! the range on its cells after an edit of another view. `CellRange` is the rectangle: the rows
//! from the row of the anchor to the row of the head, and the columns between their columns.
//! It keeps the indexes of the row blocks, thus `contains` needs no walk.

use std::ops::Range;

use crate::{Caret, Document, Selection};

use super::{
    TablePart,
    grid::{cell_in_next_row, columns_of, row_of},
    table_of,
};

/// A rectangle of cells in one table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRange {
    /// The index of the table block.
    pub table: usize,
    /// The indexes of the first and of the last row block.
    pub rows: (usize, usize),
    /// The first and the last column.
    pub columns: (usize, usize),
}

/// A move of the head of a range of cells by one cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellStep {
    /// To the cell at the left.
    Left,
    /// To the cell at the right.
    Right,
    /// To the cell in the row above.
    Up,
    /// To the cell in the row below.
    Down,
}

impl CellRange {
    /// The rectangle of cells that `selection` holds, or `None` when its anchor and its head
    /// are not in two cells of one table.
    pub fn of(document: &Document, selection: Selection) -> Option<Self> {
        let (anchor, head) = (selection.anchor.block, selection.head.block);
        let blocks = document.blocks();
        if anchor == head || !blocks[anchor].kind().is_cell() || !blocks[head].kind().is_cell() {
            return None;
        }
        let table = table_of(document, anchor)?;
        if table_of(document, head)? != table {
            return None;
        }
        let (first, second) = (row_of(document, anchor), row_of(document, head));
        let (one, two) = (anchor - first - 1, head - second - 1);
        Some(Self {
            table,
            rows: (first.min(second), first.max(second)),
            columns: (one.min(two), one.max(two)),
        })
    }

    /// The rectangle of `selection` when it holds cell `cell`, else `None`.
    pub fn holding(document: &Document, selection: Option<Selection>, cell: usize) -> Option<Self> {
        let range = Self::of(document, selection?)?;
        range
            .contains(row_of(document, cell), cell)
            .then_some(range)
    }

    /// True when the rectangle holds cell `cell` of row `row`.
    pub fn contains(self, row: usize, cell: usize) -> bool {
        let column = cell - row - 1;
        (self.rows.0..=self.rows.1).contains(&row)
            && (self.columns.0..=self.columns.1).contains(&column)
    }

    /// The cells of the rectangle, one range of indexes for each row, from the top.
    pub fn rows(self, document: &Document) -> impl Iterator<Item = Range<usize>> + '_ {
        let (first, last) = self.columns;
        // The walk stops at the last row: `successors` finds the next row before it gives one.
        let last_row = self.rows.1;
        std::iter::successors(Some(self.rows.0), move |&row| {
            (row < last_row).then(|| document.children_end(row))
        })
        .map(move |row| row + 1 + first..row + 2 + last)
    }

    /// The cells of the rectangle, row by row, from left to right.
    pub fn cells(self, document: &Document) -> impl Iterator<Item = usize> + '_ {
        self.rows(document).flatten()
    }
}

/// The selection after ⇧ with an arrow, when the head goes one cell in `step`. `None` when the
/// text keeps the key: the head is not in a cell, or it moves in the text of its cell. A range
/// of cells moves only by whole cells, and ← and → at the ends of the text of a cell start one.
/// At the edge of the table, the head stays.
pub fn extend(document: &Document, selection: Selection, step: CellStep) -> Option<Selection> {
    let head = selection.head;
    let block = &document.blocks()[head.block];
    if !block.kind().is_cell() {
        return None;
    }
    let at_edge = match step {
        CellStep::Left => head.offset == 0,
        CellStep::Right => head.offset == block.text().len(),
        CellStep::Up | CellStep::Down => false,
    };
    if !at_edge && CellRange::of(document, selection).is_none() {
        return None;
    }
    let row = row_of(document, head.block);
    let next = match step {
        CellStep::Left => (head.block > row + 1).then(|| head.block - 1),
        CellStep::Right => (head.block + 1 < document.children_end(row)).then(|| head.block + 1),
        CellStep::Up => cell_in_next_row(document, head.block, false),
        CellStep::Down => cell_in_next_row(document, head.block, true),
    };
    Some(Selection {
        anchor: selection.anchor,
        head: Caret::new(next.unwrap_or(head.block), 0),
    })
}

/// The selection of all the cells of `part`: a row from its first cell to its last cell, a
/// column from its top cell to its bottom cell, or the text of one cell. A row or a column
/// with one cell selects its text.
fn select(document: &Document, part: TablePart) -> Option<Selection> {
    let (first, last) = match part {
        TablePart::Row(row) => (row + 1, document.children_end(row) - 1),
        TablePart::Column(cell) => {
            let table = table_of(document, cell)?;
            let row = row_of(document, cell);
            let column = cell - row - 1;
            let last_row = row_of(document, document.children_end(table) - 1);
            (table + 2 + column, last_row + 1 + column)
        }
        TablePart::Cell(cell) => (cell, cell),
    };
    let len = document.blocks()[last].text().len();
    Some(Selection {
        anchor: Caret::new(first, 0),
        head: Caret::new(last, if first == last { len } else { 0 }),
    })
}

/// The selection after a click on the handle of `part`, a row or a column. With `extend`, as
/// with ⇧, it holds all the rows or the columns from the anchor of `selection` to the part.
/// Else a range of cells that holds all of the part, but not all of the table, stays, thus the
/// menu of the handle changes all the selected rows or columns.
pub fn pick(
    document: &Document,
    part: TablePart,
    selection: Option<Selection>,
    extend: bool,
) -> Option<Selection> {
    let whole = select(document, part)?;
    let Some(selection) = selection else {
        return Some(whole);
    };
    let anchor = selection.anchor.block;
    if extend
        && document.blocks()[anchor].kind().is_cell()
        && table_of(document, anchor) == table_of(document, part.cell())
    {
        let from = match part {
            TablePart::Row(_) => row_of(document, anchor),
            TablePart::Column(_) | TablePart::Cell(_) => anchor,
        };
        return Some(Selection {
            anchor: select(document, part.at(from))?.anchor,
            head: whole.head,
        });
    }
    // A rectangle that holds the first and the last cell of the part holds all of it. The whole
    // table, such as after a paste, does not tell rows from columns, thus it does not stay.
    let range = CellRange::holding(document, Some(selection), whole.head.block);
    let keep = range.is_some_and(|range| {
        let anchor = whole.anchor.block;
        let last_row = row_of(document, document.children_end(range.table) - 1);
        let last_column = columns_of(document, last_row) - 1;
        let all = range.rows == (range.table + 1, last_row) && range.columns == (0, last_column);
        range.contains(row_of(document, anchor), anchor) && !all
    });
    Some(if keep { selection } else { whole })
}

/// The cells that an action of the table menu on `part` changes: the cells of `selection` when
/// it is a range of cells that holds the cell of the part, else the cells of the part, in the
/// order of the page.
pub fn cells_of(document: &Document, part: TablePart, selection: Option<Selection>) -> Vec<usize> {
    match CellRange::holding(document, selection, part.cell()) {
        Some(range) => range.cells(document).collect(),
        None => part.cells(document),
    }
}
