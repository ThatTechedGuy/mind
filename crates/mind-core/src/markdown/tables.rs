//! What: This file is responsible for the rows and the columns of a table that got new Markdown. It finds which old
//! cell each new cell is.
//! Why: many cells of a table have the same text or no text. A cell with the id of another one puts a colour or a
//! text of the user under the wrong header, and nobody sees it at once.
//! How: with as many columns as before, the rows that are certain keep their ids: see `pairs`. One row that changed
//! between two such rows is the old row. With as many rows as before, the same is true for the columns. Each other
//! row or column is new.
// shortcut: a new row of a table with row numbers changes the texts of the rows below it, thus these rows are new and
// lose the colours of their cells. Two rows next to each other that changed are new also. Keep the ids in the
// Markdown of `page read` if a user sees it.

use std::ops::Range;

use mind_editor::Spans;

use super::{pairs::Pairs, read::Draft};

/// The places of the cells of each row of the table `table`, whose first block is at `start`.
fn rows_of(table: &[Draft], start: usize) -> Vec<Range<usize>> {
    let mut rows: Vec<Range<usize>> = Vec::new();
    for (at, block) in table.iter().enumerate().skip(1) {
        match rows.last_mut() {
            Some(cells) if block.kind.is_cell() => cells.end = start + at + 1,
            _ => rows.push(start + at + 1..start + at + 1),
        }
    }
    rows
}

/// The text and the styles of a cell.
type Key<'a> = (&'a str, &'a Spans);

/// Whether a text of the first line of the table `old` is at another place of the first line of `new`. The first row
/// has the headers, and the first column the names. Then the columns or the rows moved, and an empty cell does not
/// show it.
fn has_moved(old: &[Vec<Key<'_>>], new: &[Vec<Key<'_>>]) -> bool {
    let (Some(old), Some(new)) = (old.first(), new.first()) else {
        return false;
    };
    let mut changed = old.iter().zip(new).filter(|(old, new)| old != new);
    changed.any(|(_, new)| !new.0.is_empty() && old.contains(new))
}

/// Gives each certain row and cell of the table `new`, at the place `.1` of the new note, its place in the old note.
pub(super) fn match_table(
    old: (&[Draft], usize),
    new: (&[Draft], usize),
    places: &mut [Option<usize>],
) {
    let [old_rows, new_rows] = [old, new].map(|(table, start)| rows_of(table, start));
    let width = |rows: &[Range<usize>]| rows.first().map_or(0, Range::len);
    let [old_width, new_width] = [&old_rows, &new_rows].map(|rows| width(rows));
    let (mut rows, mut columns) = (
        Pairs::new(old_rows.len(), new_rows.len()),
        Pairs::new(old_width, new_width),
    );
    fn key((table, start): (&[Draft], usize), at: usize) -> Key<'_> {
        let cell = &table[at - start];
        (&cell.text, &cell.spans)
    }
    if old_width == new_width {
        let keys = |side, rows: &[Range<usize>]| -> Vec<Vec<_>> {
            let row = |cells: &Range<usize>| cells.clone().map(|at| key(side, at)).collect();
            rows.iter().map(row).collect()
        };
        let (old_keys, new_keys) = (keys(old, &old_rows), keys(new, &new_rows));
        if has_moved(&old_keys, &new_keys) {
            return;
        }
        rows.equal(&old_keys, &new_keys);
        rows.between(1);
        columns.between(usize::MAX);
    } else if old_rows.len() == new_rows.len() {
        let keys = |side, rows: &[Range<usize>], width| -> Vec<Vec<_>> {
            let cell = |column| {
                rows.iter()
                    .map(move |cells| key(side, cells.start + column))
            };
            (0..width).map(|column| cell(column).collect()).collect()
        };
        let old_keys = keys(old, &old_rows, old_width);
        let new_keys = keys(new, &new_rows, new_width);
        if has_moved(&old_keys, &new_keys) {
            return;
        }
        columns.equal(&old_keys, &new_keys);
        columns.between(1);
        rows.between(usize::MAX);
    }
    for (cells, row) in new_rows.into_iter().zip(rows.of_new) {
        let Some(old_cells) = row.map(|row| &old_rows[row]) else {
            continue;
        };
        places[cells.start - 1] = Some(old_cells.start - 1);
        for (cell, column) in cells.zip(&columns.of_new) {
            places[cell] = column.map(|column| old_cells.start + column);
        }
    }
}
