//! What: This file is responsible for the tables of a note that got new Markdown. It finds which row and which
//! column of the old table each row and each column of the new one is.
//! Why: many cells of a table have the same text or no text. When a cell gets the id of an equal cell in another
//! column, a merge and Undo put the text under the wrong header.
//! How: a column is the old one with the same header. A row is the old one with the same texts in these columns, or
//! else the one that most columns vote for. A row that is still alone is the old row after the last one. A new
//! header, or a header that two columns have, is the old column with the most equal texts, or else the one at its
//! place. A cell is then the old cell of its row and its column.

use std::{cmp::Reverse, collections::HashMap, ops::Range};

use mind_editor::BlockKind;

use super::{pairs::Pairs, read::Draft};

/// The rows of a table: the place of the row, and the places of its cells.
type Rows = Vec<(usize, Range<usize>)>;

/// One table: the blocks of the note, and its rows.
type Side<'a> = (&'a [Draft], &'a Rows);

/// The tables of `blocks`: the place of each table, and its rows.
fn tables_of(blocks: &[Draft]) -> Vec<(usize, Rows)> {
    let mut tables: Vec<(usize, Rows)> = Vec::new();
    for (at, block) in blocks.iter().enumerate() {
        match (block.kind, tables.last_mut()) {
            (BlockKind::Table(_), _) => tables.push((at, Rows::new())),
            (BlockKind::TableRow, Some((_, rows))) => rows.push((at, at + 1..at + 1)),
            (kind, Some((_, rows))) if kind.is_cell() => {
                if let Some((_, cells)) = rows.last_mut() {
                    cells.end = at + 1;
                }
            }
            _ => {}
        }
    }
    tables
}

/// Gives each table of `new` with its rows and cells its place in `shadow`. The other blocks keep their places.
pub(super) fn match_tables(shadow: &[Draft], new: &[Draft], places: &mut [Option<usize>]) {
    let (old_tables, new_tables) = (tables_of(shadow), tables_of(new));
    // The old table of each old block that is in a table.
    let mut table_of = vec![None; shadow.len()];
    for (table, (block, rows)) in old_tables.iter().enumerate() {
        let end = rows.last().map_or(block + 1, |(_, cells)| cells.end);
        table_of[*block..end].fill(Some(table));
    }
    let mut tables = Pairs::new(old_tables.len(), new_tables.len());
    // A table is the old one that has the most of its texts, or else the one of its table block.
    for (at, (block, rows)) in new_tables.iter().enumerate() {
        let mut count = vec![0; old_tables.len()];
        let cells = rows.iter().flat_map(|(_, cells)| cells.clone());
        for cell in cells.filter(|&cell| !new[cell].text.is_empty()) {
            if let Some(table) = places[cell].and_then(|old| table_of[old]) {
                count[table] += 1;
            }
        }
        let own = places[*block].and_then(|old| table_of[old]);
        let all = (0..count.len()).filter(|&table| tables.free[table]);
        let most = all.max_by_key(|&table| (count[table], own == Some(table)));
        if let Some(table) = most.filter(|&table| count[table] > 0 || own == Some(table)) {
            tables.set(at, table);
        }
    }
    // Only the tables tell the places now, thus no two blocks get one id.
    for (draft, place) in new.iter().zip(&mut *places) {
        let is_part = matches!(draft.kind, BlockKind::Table(_) | BlockKind::TableRow);
        if is_part || draft.kind.is_cell() || place.is_some_and(|at| table_of[at].is_some()) {
            *place = None;
        }
    }
    for ((block, rows), table) in new_tables.iter().zip(&tables.of_new) {
        if let Some((old_block, old_rows)) = table.map(|table| &old_tables[table]) {
            places[*block] = Some(*old_block);
            match_table((shadow, old_rows), (new, rows), places);
        }
    }
}

/// The text of the cell `column` of the row `row`.
fn text((blocks, rows): Side<'_>, row: usize, column: usize) -> &str {
    let cell = rows[row].1.clone().nth(column);
    cell.map_or("", |at| &blocks[at].text)
}

/// Pairs the rows that are still alone and that have some equal texts. `old` and `new` have the known columns, in
/// the same order. A text that is there once in a column before and after is a vote for two rows. A column with
/// more such texts counts more: names tell a row better than "Open" or a tick does.
fn vote(rows: &mut Pairs, old: (Side<'_>, &[usize]), new: (Side<'_>, &[usize])) {
    /// The row of each text that is there once in the column.
    fn once(side: Side<'_>, column: usize) -> HashMap<&str, Option<usize>> {
        let mut row_of = HashMap::new();
        for row in 0..side.1.len() {
            let found = row_of.entry(text(side, row, column));
            found.and_modify(|row| *row = None).or_insert(Some(row));
        }
        row_of.remove("");
        row_of
    }
    let mut votes: HashMap<(usize, usize), usize> = HashMap::new();
    let mut most = 0;
    for (&old_column, &new_column) in old.1.iter().zip(new.1) {
        let old_rows = once(old.0, old_column);
        let new_rows = once(new.0, new_column).into_iter();
        let pairs = new_rows.filter_map(|(text, row)| Some(((*old_rows.get(text)?)?, row?)));
        let pairs: Vec<(usize, usize)> = pairs.collect();
        most = most.max(pairs.len());
        for pair in &pairs {
            *votes.entry(*pair).or_default() += pairs.len();
        }
    }
    // Two rows need as many votes as the best column alone gives.
    let mut votes: Vec<_> = votes
        .into_iter()
        .filter(|(_, count)| *count >= most)
        .collect();
    votes.sort_by_key(|(pair, count)| (Reverse(*count), *pair));
    for ((old, new), _) in votes {
        if rows.free[old] && rows.of_new[new].is_none() {
            rows.set(new, old);
        }
    }
}

/// Gives each row and each cell of one table its place.
fn match_table(old: Side<'_>, new: Side<'_>, places: &mut [Option<usize>]) {
    /// The texts of each row in `columns`, or `None` for a row with no text there.
    fn texts<'a>(side: Side<'a>, columns: &[usize]) -> Vec<Option<Vec<&'a str>>> {
        let row = |row| -> Vec<&str> { columns.iter().map(|&at| text(side, row, at)).collect() };
        let rows = (0..side.1.len()).map(row);
        rows.map(|texts| Some(texts).filter(|texts| texts.iter().any(|text| !text.is_empty())))
            .collect()
    }
    if old.1.is_empty() || new.1.is_empty() {
        return;
    }
    let [old_all, new_all] = [old, new].map(|side| -> Vec<Option<&str>> {
        let columns = 0..side.1[0].1.len();
        columns.map(|column| Some(text(side, 0, column))).collect()
    });
    // A header that two columns have does not tell the column.
    let [old_once, new_once] = [&old_all, &new_all].map(|all| -> Vec<Option<&str>> {
        let is_alone = |header: &_| all.iter().filter(|other| *other == header).count() == 1;
        all.iter()
            .map(|header| header.filter(|_| is_alone(header)))
            .collect()
    });
    let mut columns = Pairs::new(old_all.len(), new_all.len());
    columns.equal(&old_once, &new_once);
    // The known columns, as in the old and in the new table.
    let known = columns.of_new.iter().enumerate();
    let (known_new, known_old): (Vec<usize>, Vec<usize>) =
        known.filter_map(|(at, old)| Some((at, (*old)?))).unzip();
    let mut rows = Pairs::new(old.1.len(), new.1.len());
    // Equal headers do not tell the columns, but with as many columns as before an equal row is the same row.
    let is_as_wide = old_all.len() == new_all.len();
    if is_as_wide {
        let all: Vec<usize> = (0..old_all.len()).collect();
        rows.equal(&texts(old, &all), &texts(new, &all));
    }
    rows.equal(&texts(old, &known_old), &texts(new, &known_new));
    vote(&mut rows, (old, &known_old), (new, &known_new));
    rows.next();
    // A new header, or one of two equal headers: the texts below it tell the column.
    for column in 0..new_all.len() {
        if columns.of_new[column].is_some() {
            continue;
        }
        let equal = |old_column: usize| {
            let rows = rows.of_new.iter().enumerate().skip(1);
            let rows = rows.filter_map(|(row, old_row)| Some((row, (*old_row)?)));
            let texts =
                rows.map(|(row, old_row)| [text(new, row, column), text(old, old_row, old_column)]);
            texts
                .filter(|[new, old]| !new.is_empty() && new == old)
                .count()
        };
        // The first of the best ones: `max_by_key` gives the last one.
        let free = (0..old_all.len())
            .rev()
            .filter(|&column| columns.free[column]);
        let most = free
            .map(|column| (equal(column), column))
            .max_by_key(|(count, _)| *count);
        if let Some((1.., old_column)) = most {
            columns.set(column, old_column);
        }
    }
    columns.equal(&old_all, &new_all);
    // With as many columns as before, a new header at the same place is a new name.
    if is_as_wide {
        columns.next();
    }
    for ((row, cells), old_row) in new.1.iter().zip(&rows.of_new) {
        let Some((old_row, old_cells)) = old_row.map(|row| &old.1[row]) else {
            continue;
        };
        places[*row] = Some(*old_row);
        for (cell, column) in cells.clone().zip(&columns.of_new) {
            places[cell] = column.and_then(|column| old_cells.clone().nth(column));
        }
    }
}
