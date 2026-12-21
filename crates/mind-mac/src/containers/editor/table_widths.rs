//! What: This file is responsible for the widths of the columns of a table in the editor. It puts
//! a drag edge at the right of each cell of the table under the pointer. It also makes a table as
//! wide as the page with "Fit to page width".
//! Why: as in Notion, the user sets the width of a column with a drag of its edge (step 5.7 of
//! Slice 5). The widths are in the kind of the table block, thus a new width is one `SetKinds` op:
//! one ⌘Z, and one row in the database.
//! How: the edge of a cell is the edge of a picture (`with_trailing_edge`), and its drag carries a
//! `ResizeBlock` with the table block and the column. Thus the drag of `resize` keeps the width
//! under the pointer, each row of the table on the screen shows it, and the mouse up gives one
//! `SetKinds` op. The rules of `mind_editor::table` keep the width in its limits. Only the first
//! 24 columns keep their own width, thus only their cells get an edge. `fit_table` gives
//! `table::fit` the room of the table on the page.

use gpui_kit::{Axis, Div, Stateful};
use mind_editor::{
    Table,
    table::{self, TablePart},
};

use super::{
    block_view::BlockView,
    resize::{ResizeBlock, on_resize},
    *,
};
use crate::{components::resize_edge::with_trailing_edge, theme::REM_SIZE};

impl BlockView {
    /// `cell_box`, the box of cell `cell` at column `column` of table `table`, with a drag edge
    /// at its right that sets the width of the column. The edge has the id `("column-edge",
    /// cell)`. A column after the first 24 gets no edge.
    pub(super) fn with_column_edge(
        &self,
        cell_box: Stateful<Div>,
        cell: usize,
        (table, column): (BlockId, usize),
    ) -> Stateful<Div> {
        if column >= Table::COLUMNS {
            return cell_box;
        }
        let drag = ResizeBlock {
            view: self.editor_id,
            block: table,
            column,
        };
        let on_resize = on_resize(&self.editor, drag);
        let edge = ("column-edge", cell as u64);
        with_trailing_edge(cell_box.relative(), edge, Axis::Horizontal, drag, on_resize)
    }
}

impl EditorView {
    /// Makes the table of `part` as wide as its room on the page, in one `SetKinds` op.
    pub(super) fn fit_table(&mut self, part: TablePart, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let Some(table) = table::table_of(document, part.block()) else {
            return;
        };
        let rem = Theme::global(cx).rem_size();
        let room = self.table_room(document.blocks()[table].depth(), rem);
        let page = room / rem * f32::from(REM_SIZE);
        let ops = table::fit(document, table, page).into_iter().collect();
        self.apply(ops, cx);
        cx.notify();
    }
}
