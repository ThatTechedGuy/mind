//! What: This file is responsible for the rows and the columns of a table that got new Markdown. It finds which old
//! cell each new cell is.
//! Why: many cells of a table have the same text or no text. A cell with the id of another one puts a colour or a
//! text of the user under the wrong header, and nobody sees it at once.
//! How: with as many columns as before, the rows that are certain keep their ids: see `pairs`. One row that changed
//! between two such rows is the old row. With as many rows as before, the same is true for the columns. Each other
//! row or column is new.
// shortcut: a new row of a table with row numbers changes the texts of the rows below it, thus these rows are new and
// lose the colours of their cells. Two rows next to each other that changed are new also. After a
// sort, a row between two certain rows can be another task with the same number, and it keeps the colours of the old
// one. Keep the ids in the
// Markdown of `page read` if a user sees it.

use mind_editor::Spans;

use super::{pairs::Pairs, read::Draft};

/// The text and the styles of a cell.
type Key<'a> = (&'a str, &'a Spans);

/// The cells of each row of the table `table`. The reader gives each row the same number of cells.
fn rows_of(table: &[Draft]) -> Vec<Vec<Key<'_>>> {
    let rows = table[1..].chunk_by(|_, next| next.kind.is_cell());
    let cells = rows.map(|row| row[1..].iter().map(|cell| (&*cell.text, &cell.spans)));
    cells.map(Iterator::collect).collect()
}

/// The columns of `rows`.
fn columns_of<'a>(rows: &[Vec<Key<'a>>]) -> Vec<Vec<Key<'a>>> {
    let columns = 0..rows[0].len();
    let cells = columns.map(|column| rows.iter().map(move |row| row[column]));
    cells.map(Iterator::collect).collect()
}

/// Whether a text of the first line of the table `old` left its place and is at another place of the first line of
/// `new`. The first row has the headers, and the first column the names. Then the columns or the rows moved, and an
/// empty cell does not show it. A second "x" in a row moves nothing.
fn has_moved(old: &[Vec<Key<'_>>], new: &[Vec<Key<'_>>]) -> bool {
    let mut changed = old[0].iter().zip(&new[0]).filter(|(old, new)| old != new);
    let left: Vec<_> = changed.clone().map(|(old, _)| old).collect();
    changed.any(|(_, new)| !new.0.is_empty() && left.contains(&new))
}

/// Gives each certain row and cell of the table `new`, at the place `.1` of the new note, its place in the old note.
pub(super) fn match_table(
    (old, old_start): (&[Draft], usize),
    (new, new_start): (&[Draft], usize),
    places: &mut [Option<usize>],
) {
    let (old, new) = (rows_of(old), rows_of(new));
    let [old_width, new_width] = [&old, &new].map(|rows| rows.first().map_or(0, Vec::len));
    let is_by_row = old_width == new_width;
    if !is_by_row && old.len() != new.len() {
        return;
    }
    let height = new.len();
    let [old, new] = [old, new].map(|rows| match is_by_row {
        true => rows,
        false => columns_of(&rows),
    });
    if has_moved(&old, &new) {
        return;
    }
    let mut pairs = Pairs::new(old.len(), new.len());
    pairs.equal(&old, &new);
    pairs.between(1);
    // A changed row with its texts at other places is a new row. Two equal rows are not moved.
    for (at, place) in pairs.of_new.iter_mut().enumerate() {
        *place = place.filter(|&place| !has_moved(&old[place..], &new[at..]));
    }
    let (rows, columns) = match is_by_row {
        true => (pairs.of_new, (0..new_width).map(Some).collect()),
        false => ((0..height).map(Some).collect(), pairs.of_new),
    };
    for (at, row) in rows.into_iter().enumerate() {
        let Some(row) = row else { continue };
        let (old_row, new_row) = (
            old_start + 1 + row * (old_width + 1),
            new_start + 1 + at * (new_width + 1),
        );
        places[new_row] = Some(old_row);
        for (at, column) in columns.iter().enumerate() {
            places[new_row + 1 + at] = column.map(|column| old_row + 1 + column);
        }
    }
}
