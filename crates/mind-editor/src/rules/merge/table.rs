//! What: This file is responsible for the tables of a merged page. Each cell gets the place of its column, and
//! each row gets the same number of cells.
//! Why: one side can add or remove a column while the other side adds a row. The rows then have other lengths,
//! and a value must not go under the header of another column. Undo has the same case: its old text has the
//! rows that the user made since.
//! How: a cell keeps its id, thus a cell of two sides shows which column of one side is which column of the
//! other side. The columns get the order of the side that moved them. A new column goes after the column that
//! was before it. A row with no cell for a column gets an empty one.
// shortcut: the widths stay as in the table block. When both sides add or remove a column, a column can get the
// width of its neighbour. Move the widths with the columns if a user sees it.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    ops::Range,
};

use crate::{Block, BlockId, BlockKind, Document};

/// Whether `block` is a row or a cell.
pub(super) fn is_part(block: &Block) -> bool {
    block.kind() == BlockKind::TableRow || block.kind().is_cell()
}

fn is_table(block: &Block) -> bool {
    block.kind().table().is_some()
}

/// The rows with one number of cells, of one table on one side. The rows that the user made since an old text
/// can have another number.
struct Layout {
    side: usize,
    table: BlockId,
    rows: usize,
    /// The numbers of its columns in `Columns::group`.
    columns: Range<usize>,
}

/// The columns of all the tables of the sides.
#[derive(Default)]
struct Columns {
    layouts: Vec<Layout>,
    /// The group of each column. The columns of a group are one column on different sides.
    group: Vec<usize>,
    /// The layouts that have a column in each group.
    layouts_of: Vec<Vec<usize>>,
    /// A column of each cell.
    of: HashMap<BlockId, usize>,
}

impl Columns {
    fn new(sides: [&Document; 3]) -> Self {
        let mut columns = Self::default();
        for (side, document) in sides.iter().enumerate() {
            let mut known: HashMap<(BlockId, usize), usize> = HashMap::new();
            let (mut table, blocks) = (None, document.blocks());
            for (at, block) in blocks.iter().enumerate() {
                if is_table(block) {
                    table = Some(block.id());
                }
                let Some(table) = table.filter(|_| block.kind() == BlockKind::TableRow) else {
                    continue;
                };
                let cells = blocks[at + 1..].iter();
                let cells: Vec<BlockId> = cells
                    .take_while(|block| block.kind().is_cell())
                    .map(Block::id)
                    .collect();
                let layout = *known.entry((table, cells.len())).or_insert_with(|| {
                    let start = columns.group.len();
                    for column in start..start + cells.len() {
                        columns.group.push(column);
                        columns.layouts_of.push(vec![columns.layouts.len()]);
                    }
                    columns.layouts.push(Layout {
                        side,
                        table,
                        rows: 0,
                        columns: start..start + cells.len(),
                    });
                    columns.layouts.len() - 1
                });
                columns.layouts[layout].rows += 1;
                for (cell, column) in cells
                    .into_iter()
                    .zip(columns.layouts[layout].columns.clone())
                {
                    let same = *columns.of.entry(cell).or_insert(column);
                    columns.join(same, column);
                }
            }
        }
        columns
    }

    /// Makes one group of the groups of two columns. Two columns of one layout never are one column.
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.group[a], self.group[b]);
        let has = |layout: &usize| self.layouts_of[a].contains(layout);
        if a == b || self.layouts_of[b].iter().any(has) {
            return;
        }
        let moved = std::mem::take(&mut self.layouts_of[b]);
        for &layout in &moved {
            for column in self.layouts[layout].columns.clone() {
                if self.group[column] == b {
                    self.group[column] = a;
                }
            }
        }
        self.layouts_of[a].extend(moved);
    }

    /// The groups of `layout`, from the left.
    fn groups(&self, layout: &Layout) -> &[usize] {
        &self.group[layout.columns.clone()]
    }

    /// The groups of the columns of `table`, from the left.
    fn order(&self, table: BlockId) -> Vec<usize> {
        let layouts = self.layouts.iter().filter(|layout| layout.table == table);
        let mut layouts: Vec<&Layout> = layouts.collect();
        let main = |side: usize| {
            let own = layouts.iter().filter(|layout| layout.side == side);
            own.max_by_key(|layout| layout.rows)
                .map_or(&[][..], |layout| self.groups(layout))
        };
        let in_both = |groups: &[usize], other: &[usize]| -> Vec<usize> {
            let both = groups.iter().filter(|group| other.contains(group));
            both.copied().collect()
        };
        let (mine, base) = (main(0), main(2));
        let i_moved = in_both(mine, base) != in_both(base, mine);
        layouts.sort_by_key(|layout| {
            let first = usize::from(!i_moved);
            (layout.side != first, layout.side, Reverse(layout.rows))
        });
        let mut order: Vec<usize> = Vec::new();
        for layout in layouts {
            let mut next = 0;
            for &group in self.groups(layout) {
                let at = order.iter().position(|&known| known == group);
                let at = at.unwrap_or_else(|| {
                    order.insert(next, group);
                    next
                });
                next = at + 1;
            }
        }
        order
    }

    /// Puts each cell of `rows`, the rows of `table`, at the place of its column.
    fn align(&self, table: BlockId, rows: &mut [(Block, Vec<Block>)]) {
        let group = |cell: &Block| self.group[self.of[&cell.id()]];
        let groups: Vec<Vec<usize>> = rows
            .iter()
            .map(|(_, cells)| cells.iter().map(group).collect())
            .collect();
        let has_each_one_time = groups[0].iter().collect::<HashSet<_>>().len() == groups[0].len();
        if has_each_one_time && groups.iter().all(|row| *row == groups[0]) {
            return;
        }
        let mut order = self.order(table);
        order.retain(|column| {
            let mut cells = rows.iter().flat_map(|(_, cells)| cells);
            let is_blank = cells.all(|cell| group(cell) != *column || cell.text().is_empty());
            let count = groups.iter().filter(|row| row.contains(column)).count();
            let is_old = self.layouts_of[*column]
                .iter()
                .any(|&layout| self.layouts[layout].side == 2);
            // One side removed the column, and the other side wrote nothing in it.
            count > 0 && !(is_old && is_blank && count < rows.len())
        });
        let places = order.iter().enumerate();
        let places: HashMap<usize, usize> = places.map(|(at, &group)| (group, at)).collect();
        let mut width = order.len();
        for (_, cells) in &mut *rows {
            let mut places_of_row: Vec<Option<Block>> = vec![None; order.len()];
            for cell in cells.drain(..) {
                match places.get(&group(&cell)) {
                    Some(&at) if places_of_row[at].is_none() => places_of_row[at] = Some(cell),
                    // Two cells of a row say that they have one column. No text goes.
                    _ if !cell.text().is_empty() => places_of_row.push(Some(cell)),
                    _ => {}
                }
            }
            let blank = || Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, 0);
            cells.extend(
                places_of_row
                    .into_iter()
                    .map(|cell| cell.unwrap_or_else(blank)),
            );
            width = width.max(cells.len());
        }
        for (_, cells) in rows {
            cells.resize_with(width, || {
                Block::new(BlockId::new(), String::new()).with_kind(BlockKind::CELL, 0)
            });
        }
    }
}

/// Makes each table of `blocks` whole. `sides` has the pages that they come from: mine, theirs, and the base. A
/// table that lost all its cells goes, such as when each side removed one of two rows.
pub(super) fn repair(blocks: &mut Vec<Block>, sides: [&Document; 3]) {
    if !blocks.iter().any(is_table) {
        return;
    }
    let columns = Columns::new(sides);
    // From the end, thus the places of the tables before stay correct.
    let mut before = blocks.len();
    while let Some(table) = blocks[..before].iter().rposition(is_table) {
        before = table;
        let (id, depth) = (blocks[table].id(), blocks[table].depth());
        let parts = blocks[table + 1..]
            .iter()
            .take_while(|block| is_part(block));
        let end = table + 1 + parts.count();
        // One side can move the table to the left, and the other side writes after it. Only a table has
        // blocks inside it.
        let deeper = blocks[end..]
            .iter()
            .take_while(|block| block.depth() > depth);
        let deeper = end..end + deeper.count();
        let by = blocks
            .get(end)
            .map_or(0, |block| block.depth().saturating_sub(depth));
        for block in &mut blocks[deeper] {
            let new = block.depth().saturating_sub(by).max(depth);
            *block = block.clone().with_kind(block.kind(), new);
        }
        let mut rows: Vec<(Block, Vec<Block>)> = Vec::new();
        for block in blocks.drain(table + 1..end) {
            match rows.last_mut() {
                Some((_, cells)) if block.kind().is_cell() => cells.push(block),
                _ => rows.push((block, Vec::new())),
            }
        }
        if !rows.is_empty() {
            columns.align(id, &mut rows);
        }
        if rows.iter().all(|(_, cells)| cells.is_empty()) {
            blocks.remove(table);
            continue;
        }
        let parts = rows.into_iter().flat_map(|(row, cells)| {
            let row = row.with_kind(BlockKind::TableRow, depth.saturating_add(1));
            let cells = cells.into_iter().map(move |cell| {
                let kind = cell.kind();
                cell.with_kind(kind, depth.saturating_add(2))
            });
            std::iter::once(row).chain(cells)
        });
        blocks.splice(table + 1..table + 1, parts.collect::<Vec<_>>());
    }
}
