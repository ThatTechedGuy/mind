//! What: This file is responsible for the tables of a merged page. Each cell gets the place of its column, and
//! each row gets the same number of cells.
//! Why: one side can add or remove a column while the other side adds a row. The rows then have other lengths,
//! and a value must not go under the header of another column. Undo has the same case: its old text has the
//! rows that the user made since.
//! How: a cell keeps its id, thus the cells of the base show which column of one side is which column of the
//! other side. The columns get the order of the side that moved them. A new column goes after the column that
//! was before it. When one side removed a row or a column and the other side wrote in it, it stays with all
//! its cells. A row with no cell for a column gets an empty one.
// shortcut: the widths stay as in the table block. When both sides add or remove a column, a column can get the
// width of its neighbour. Move the widths with the columns if a user sees it.

use std::{
    collections::{HashMap, HashSet},
    mem,
};

use crate::{Block, BlockId, BlockKind, Document};

/// A row with its cells.
type Row<'a> = (BlockId, Vec<&'a Block>);

/// The rows of each table of one page.
type Tables<'a> = HashMap<BlockId, Vec<Row<'a>>>;

/// The known columns of the places of a row, and the rows with them.
type Form<'a, 'b> = (Vec<Option<usize>>, Vec<&'b Vec<&'a Block>>);

/// Whether `block` is a row or a cell.
pub(super) fn is_part(block: &Block) -> bool {
    block.kind() == BlockKind::TableRow || block.kind().is_cell()
}

fn is_table(block: &Block) -> bool {
    block.kind().table().is_some()
}

fn tables_of(document: &Document) -> Tables<'_> {
    let (mut tables, mut table) = (Tables::new(), None);
    for block in document.blocks() {
        if is_table(block) {
            table = Some(tables.entry(block.id()).or_default());
        } else if let Some(rows) = &mut table {
            match rows.last_mut() {
                Some((_, cells)) if block.kind().is_cell() => cells.push(block),
                _ if block.kind() == BlockKind::TableRow => rows.push((block.id(), Vec::new())),
                _ => {}
            }
        }
    }
    tables
}

/// The numbers of the columns of `rows` from the left, for each form of a row. `of` has the columns of the known
/// cells, and gets the others. Two rows have one form when no place has two known columns.
fn columns(rows: &[Row<'_>], of: &mut HashMap<BlockId, usize>) -> Vec<Vec<usize>> {
    let mut forms: Vec<Form<'_, '_>> = Vec::new();
    for (_, cells) in rows {
        let known: Vec<_> = cells
            .iter()
            .map(|cell| of.get(&cell.id()).copied())
            .collect();
        let joined = forms.iter_mut().find_map(|(form, rows)| {
            let pairs = form.iter().zip(&known);
            let fits = form.len() == known.len()
                && pairs
                    .clone()
                    .all(|(a, b)| a == b || a.is_none() || b.is_none());
            let all: Vec<_> = pairs.map(|(a, b)| a.or(*b)).collect();
            let mut seen = HashSet::new();
            let is_new = all.iter().flatten().all(|column| seen.insert(*column));
            (fits && is_new).then_some((form, rows, all))
        });
        match joined {
            Some((form, rows, all)) => {
                *form = all;
                rows.push(cells);
            }
            None => forms.push((known, vec![cells])),
        }
    }
    let mut next = of.values().max().map_or(0, |last| last + 1);
    let forms = forms.into_iter().map(|(form, rows)| {
        let form: Vec<usize> = (form.into_iter().zip(next..))
            .map(|(column, new)| column.unwrap_or(new))
            .collect();
        next += form.len();
        for cells in rows {
            let ids = cells.iter().map(|cell| cell.id());
            of.extend(ids.zip(form.iter().copied()));
        }
        form
    });
    forms.collect()
}

/// Puts each cell of `rows` at the place of its column. `sides` has the rows of the table in mine, theirs, and
/// the base.
fn align(rows: &mut [(Block, Vec<Block>)], sides: [&[Row<'_>]; 3]) {
    let mut of = HashMap::new();
    let [base, mine, theirs] = [2, 0, 1].map(|side| columns(sides[side], &mut of));
    let in_both = |a: &[Vec<usize>], b: &[Vec<usize>]| -> Vec<usize> {
        let [a, b] = [a, b].map(|forms| forms.iter().max_by_key(|form| form.len()));
        let (a, b) = (a.into_iter().flatten(), b.into_iter().flatten());
        let b: HashSet<_> = b.collect();
        a.filter(|column| b.contains(column)).copied().collect()
    };
    let (first, second) = match in_both(&mine, &base) == in_both(&base, &mine) {
        true => (theirs, mine),
        false => (mine, theirs),
    };
    let mut order: Vec<usize> = Vec::new();
    for form in first.iter().chain(&second) {
        let mut next = 0;
        for column in form {
            let at = order.iter().position(|known| known == column);
            next = 1 + at.unwrap_or_else(|| {
                order.insert(next, *column);
                next
            });
        }
    }
    let is_old: HashSet<usize> = base.into_iter().flatten().collect();
    // One side removed the column, and the other side wrote nothing in it.
    order.retain(|column| {
        let cells = rows.iter().flat_map(|(_, cells)| cells);
        let cells: Vec<_> = cells
            .filter(|cell| of.get(&cell.id()) == Some(column))
            .collect();
        let is_whole = !is_old.contains(column) || cells.len() >= rows.len();
        !cells.is_empty() && (is_whole || cells.iter().any(|cell| !cell.text().is_empty()))
    });
    // The cells of a removed row or column that stays.
    let mut gone: HashMap<(BlockId, usize), &Block> = HashMap::new();
    for (row, cells) in sides.into_iter().flatten() {
        for cell in cells {
            gone.entry((*row, of[&cell.id()])).or_insert(cell);
        }
    }
    let blank = || Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, 0);
    for (row, cells) in &mut *rows {
        let mut old = mem::take(cells);
        cells.extend(order.iter().map(|column| {
            let at = old
                .iter()
                .position(|cell| of.get(&cell.id()) == Some(column));
            let other = || gone.get(&(row.id(), *column)).map(|cell| (*cell).clone());
            at.map(|at| old.remove(at))
                .or_else(other)
                .unwrap_or_else(blank)
        }));
        // Two cells of a row say that they have one column. No text goes.
        cells.extend(old.into_iter().filter(|cell| !cell.text().is_empty()));
    }
    let width = rows.iter().map(|(_, cells)| cells.len()).max();
    for (_, cells) in rows {
        cells.resize_with(width.unwrap_or(0), blank);
    }
}

/// Makes each table of `blocks` whole. `sides` has the pages that they come from: mine, theirs, and the base. A
/// table that lost all its cells goes, such as when each side removed one of two rows.
pub(super) fn repair(blocks: &mut Vec<Block>, sides: [&Document; 3]) {
    if !blocks.iter().any(is_table) {
        return;
    }
    let sides = sides.map(tables_of);
    let mut old = mem::take(blocks).into_iter().peekable();
    // One side can move a table to the left, and the other side writes after it. Only a table has blocks inside
    // it, thus the blocks after a table of the depth `.0` go to the left by `.1`.
    let mut left: Option<(u8, u8)> = None;
    while let Some(mut block) = old.next() {
        left = left.filter(|(depth, _)| block.depth() > *depth);
        if let Some((depth, by)) = left {
            let (kind, new) = (block.kind(), block.depth().saturating_sub(by).max(depth));
            block = block.with_kind(kind, new);
        }
        if !is_table(&block) {
            blocks.push(block);
            continue;
        }
        let (id, depth) = (block.id(), block.depth());
        let mut rows: Vec<(Block, Vec<Block>)> = Vec::new();
        while let Some(part) = old.next_if(is_part) {
            match rows.last_mut() {
                Some((_, cells)) if part.kind().is_cell() => cells.push(part),
                _ => rows.push((part, Vec::new())),
            }
        }
        if let Some(next) = old.peek().filter(|next| next.depth() > depth) {
            left = Some((depth, next.depth() - depth));
        }
        let of_sides = [0, 1, 2].map(|side| sides[side].get(&id).map_or(&[][..], Vec::as_slice));
        align(&mut rows, of_sides);
        if rows.iter().all(|(_, cells)| cells.is_empty()) {
            continue;
        }
        blocks.push(block);
        for (row, cells) in rows {
            blocks.push(row.with_kind(BlockKind::TableRow, depth.saturating_add(1)));
            blocks.extend(cells.into_iter().map(|cell| {
                let kind = cell.kind();
                cell.with_kind(kind, depth.saturating_add(2))
            }));
        }
    }
}
