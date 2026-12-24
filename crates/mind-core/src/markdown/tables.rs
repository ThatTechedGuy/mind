//! What: This file is responsible for the tables of a note that got new Markdown. It finds which row and which
//! column of the old table each row and each column of the new one is.
//! Why: many cells of a table have the same text or no text. When a cell gets the id of an equal cell in another
//! column, a merge and Undo put the text under the wrong header.
//! How: a column is the old one with the same header. A row is the old one with the same texts in these columns, or
//! else with one same text, from the left. A row that is still alone is the old row after the last one. A new
//! header, or a header that two columns have, is the old column with the most equal texts, or else the one at its
//! place. A cell is then the old cell of its row and its column.

use std::{collections::HashMap, hash::Hash, ops::Range};

use mind_editor::{BlockKind, common};

use super::read::Draft;

/// The rows of a table: the place of the row, and the places of its cells.
type Rows = Vec<(usize, Range<usize>)>;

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

/// Which old item each new item is.
struct Pairs {
    of_new: Vec<Option<usize>>,
    /// Whether no new item is this old item.
    free: Vec<bool>,
}

impl Pairs {
    fn new(old: usize, new: usize) -> Self {
        Self {
            of_new: vec![None; new],
            free: vec![true; old],
        }
    }

    fn set(&mut self, at: usize, old: usize) {
        self.of_new[at] = Some(old);
        self.free[old] = false;
    }

    /// Pairs the items that are still alone and have the same key: first those in the same order, and then
    /// those that moved. An item with no key stays alone.
    fn equal<K: Eq + Hash>(&mut self, old: &[Option<K>], new: &[Option<K>]) {
        let olds = (0..old.len()).filter(|&at| self.free[at] && old[at].is_some());
        let olds: Vec<usize> = olds.collect();
        let news = (0..new.len()).filter(|&at| self.of_new[at].is_none() && new[at].is_some());
        let news: Vec<usize> = news.collect();
        let keys = |places: &[usize], keys| -> Vec<&K> {
            let keys: &[Option<K>] = keys;
            places.iter().filter_map(|&at| keys[at].as_ref()).collect()
        };
        for (a, b) in common(&keys(&olds, old), &keys(&news, new)) {
            self.set(news[b], olds[a]);
        }
        let mut waiting: HashMap<&K, Vec<usize>> = HashMap::new();
        for &at in olds.iter().rev().filter(|&&at| self.free[at]) {
            waiting
                .entry(old[at].as_ref().expect("it has a key"))
                .or_default()
                .push(at);
        }
        for at in news {
            let key = new[at].as_ref().filter(|_| self.of_new[at].is_none());
            if let Some(old) = key.and_then(|key| waiting.get_mut(key)?.pop()) {
                self.set(at, old);
            }
        }
    }

    /// Pairs each item that is still alone with the old item after the last one.
    fn next(&mut self) {
        let mut next = 0;
        for at in 0..self.of_new.len() {
            if self.of_new[at].is_none() && self.free.get(next) == Some(&true) {
                self.set(at, next);
            }
            next = self.of_new[at].map_or(next, |old| old + 1);
        }
    }
}

/// Gives each row and each cell of `new` its place in `shadow`. The other blocks keep their places.
pub(super) fn match_tables(shadow: &[Draft], new: &[Draft], places: &mut [Option<usize>]) {
    let (old_tables, new_tables) = (tables_of(shadow), tables_of(new));
    // The old table of each old row and cell.
    let mut table_of = vec![None; shadow.len()];
    for (table, (_, rows)) in old_tables.iter().enumerate() {
        for (row, cells) in rows {
            table_of[*row..cells.end].fill(Some(table));
        }
    }
    let is_part = |draft: &Draft| draft.kind == BlockKind::TableRow || draft.kind.is_cell();
    let mut tables = Pairs::new(old_tables.len(), new_tables.len());
    // A table is the old one that has the most of its texts, or else the one of its table block.
    for (at, (block, rows)) in new_tables.iter().enumerate() {
        let mut count = vec![0; old_tables.len()];
        for cell in rows.iter().flat_map(|(_, cells)| cells.clone()) {
            if let Some(table) = places[cell].and_then(|old| table_of[old])
                && !new[cell].text.is_empty()
            {
                count[table] += 1;
            }
        }
        let own = old_tables
            .iter()
            .position(|(old, _)| places[*block] == Some(*old));
        let all = (0..count.len()).filter(|&table| tables.free[table]);
        let most = all.max_by_key(|&table| (count[table], own == Some(table)));
        if let Some(table) = most.filter(|&table| count[table] > 0 || own == Some(table)) {
            tables.set(at, table);
        }
    }
    // Only the tables tell the places now, thus no two blocks get one id.
    let is_old_table = |at: usize| matches!(shadow[at].kind, BlockKind::Table(_));
    for (draft, place) in new.iter().zip(&mut *places) {
        let is_table = matches!(draft.kind, BlockKind::Table(_));
        if is_part(draft)
            || is_table
            || place.is_some_and(|at| table_of[at].is_some() || is_old_table(at))
        {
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

/// Gives each row and each cell of one table its place.
fn match_table(old: (&[Draft], &Rows), new: (&[Draft], &Rows), places: &mut [Option<usize>]) {
    fn text<'a>((blocks, rows): (&'a [Draft], &Rows), row: usize, column: usize) -> &'a str {
        let cells = rows[row].1.clone();
        cells
            .skip(column)
            .map(|at| &*blocks[at].text)
            .next()
            .unwrap_or("")
    }
    fn width((_, rows): (&[Draft], &Rows)) -> usize {
        rows.iter().map(|(_, cells)| cells.len()).max().unwrap_or(0)
    }
    if old.1.is_empty() || new.1.is_empty() {
        return;
    }
    // The headers of a table. With `once`, a header that is there more than one time is `None`.
    let headers = |side, once: bool| -> Vec<Option<&str>> {
        let all: Vec<&str> = (0..width(side))
            .map(|column| text(side, 0, column))
            .collect();
        let is_alone = |header: &str| all.iter().filter(|other| **other == header).count() == 1;
        let headers = all.iter().copied();
        headers
            .map(|header| Some(header).filter(|header| !once || is_alone(header)))
            .collect()
    };
    let mut columns = Pairs::new(width(old), width(new));
    let (old_once, new_once) = (headers(old, true), headers(new, true));
    columns.equal(&old_once, &new_once);
    // With as many columns as before, a new header at the same place is a new name. The texts tell more when two
    // columns have one header.
    let is_as_wide = width(old) == width(new);
    if is_as_wide && old_once.iter().chain(&new_once).all(Option::is_some) {
        columns.next();
    }
    // The known columns, as in the old and in the new table.
    let known = columns.of_new.iter().enumerate();
    let (known_new, known_old): (Vec<usize>, Vec<usize>) =
        known.filter_map(|(at, old)| Some((at, (*old)?))).unzip();
    let texts = |side: (&'_ [Draft], &Rows), columns: &[usize]| -> Vec<Option<Vec<String>>> {
        let row = |row| {
            columns
                .iter()
                .map(|&column| text(side, row, column).to_owned())
                .collect()
        };
        (0..side.1.len())
            .map(|at| {
                Some(row(at))
                    .filter(|texts: &Vec<String>| texts.iter().any(|text| !text.is_empty()))
            })
            .collect()
    };
    let mut rows = Pairs::new(old.1.len(), new.1.len());
    rows.equal(&texts(old, &known_old), &texts(new, &known_new));
    for (&old_column, &new_column) in known_old.iter().zip(&known_new) {
        rows.equal(&texts(old, &[old_column]), &texts(new, &[new_column]));
    }
    rows.next();
    // A new header, or one of two equal headers: the texts below it tell the column.
    for column in 0..columns.of_new.len() {
        if columns.of_new[column].is_some() {
            continue;
        }
        let equal = |&old_column: &usize| {
            let rows = rows.of_new.iter().enumerate().skip(1);
            let equal = rows.filter(|(row, old_row)| {
                let new_text = text(new, *row, column);
                !new_text.is_empty()
                    && old_row.is_some_and(|row| text(old, row, old_column) == new_text)
            });
            equal.count()
        };
        let free = (0..columns.free.len()).filter(|&column| columns.free[column]);
        let most = free
            .map(|column| (equal(&column), column))
            .max_by_key(|(count, column)| (*count, std::cmp::Reverse(*column)));
        if let Some((1.., old_column)) = most {
            columns.set(column, old_column);
        }
    }
    columns.equal(&headers(old, false), &headers(new, false));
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
