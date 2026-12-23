//! What: This file is responsible for the menu of a table in the iPhone app, and for the widths of
//! its columns.
//! Why: the user changes the rows and the columns with the same entries as on the Mac. With no
//! pointer, one menu on a cell has the entries of its row, of its column, and of the table.
//! How: `mind_editor::table` has the entries, their names, and their ops. Swift names an entry by its
//! number in the menu of a cell. The fill needs a colour, thus Swift asks it and calls `set_fill`.
//! The width of the page comes from Swift.

use boltffi::*;
use mind_editor::{
    Caret,
    table::{self, TableAction, TablePart},
};
use uuid::Uuid;

use super::{Change, Editor, State};
use crate::lock;

/// One entry of the menu of a cell.
#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEntry {
    /// The number of the entry, for `table_action`.
    pub number: u32,
    /// The name of the entry.
    pub name: String,
    /// Whether the entry is on, such as the header row.
    pub on: bool,
    /// Whether the entry removes a part of the table.
    pub removes: bool,
    /// Whether the entry needs a colour: then the pick calls `set_fill`.
    pub asks_colour: bool,
}

/// The entries of the menu of a cell. A cell of any index has the same ones.
fn entries() -> &'static [TableAction] {
    TableAction::of(TablePart::Cell(0))
}

#[export]
impl Editor {
    /// The entries of the menu of cell `cell`.
    pub fn table_menu(&self, cell: Uuid) -> Vec<TableEntry> {
        let state = lock(&self.state);
        let Some(index) = state.index(cell) else {
            return Vec::new();
        };
        let entry = |(number, &action): (usize, &TableAction)| TableEntry {
            number: number as u32,
            name: action.name().to_owned(),
            on: action.is_on(&state.document, index),
            removes: action.removes(),
            asks_colour: action == TableAction::Fill,
        };
        entries().iter().enumerate().map(entry).collect()
    }

    /// Does the entry `number` of the menu of cell `cell`. `page` is the width of the page for the
    /// table.
    pub fn table_action(&self, cell: Uuid, number: u32, page: f32) -> Change {
        self.change(|state| {
            let index = state.index(cell)?;
            let action = *entries().get(number as usize)?;
            if action == TableAction::FitToPageWidth {
                let table = table::table_of(&state.document, index)?;
                state.edit(table::fit(&state.document, table, page));
                return None;
            }
            let (ops, caret): (_, Option<Caret>) =
                table::edit(&state.document, TablePart::Cell(index), action, None)?;
            state.edit(ops);
            caret
        })
    }

    /// Gives the column of cell `cell` the width `width`.
    pub fn set_column_width(&self, cell: Uuid, width: f32) -> Change {
        self.change(|state| {
            let index = state.index(cell)?;
            let table = table::table_of(&state.document, index)?;
            let column = state.column(index);
            state.set_kind(table, |kind| match kind.table() {
                Some(values) => {
                    mind_editor::BlockKind::Table(table::with_width(values, column, width))
                }
                None => kind,
            });
            None
        })
    }

    /// Moves the column of cell `cell` one place to the right, or to the left for `left`.
    pub fn move_column(&self, cell: Uuid, left: bool) -> Change {
        self.change(|state| {
            let index = state.index(cell)?;
            let table = table::table_of(&state.document, index)?;
            let column = state.column(index);
            // The gap at the other side of the next column.
            let gap = if left {
                column.checked_sub(1)?
            } else {
                column + 2
            };
            let ops = table::move_column(&state.document, table, column, gap);
            state.edit(ops.into_iter().flatten());
            None
        })
    }
}

impl State {
    /// The number of the column of the cell at `index`, from 0.
    fn column(&self, index: usize) -> usize {
        index - table::row_of(&self.document, index) - 1
    }
}
