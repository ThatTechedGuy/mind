//! What: This file is responsible for the horizontal scroll of a table that is wider than the
//! page. It keeps the scroll of each table, and it gives the room of a table on the page.
//! Why: a drag of the edge of a column, or new columns, can make a table wider than the page
//! (step 5.7 of Slice 5). Each row of a table is its own item of the list, and the list draws
//! only the rows on the screen, but all the rows of one table must move together.
//! How: the editor keeps one offset for each table, by the id of the table. Each row gets the
//! offset of its table as a prop, and draws its cells moved left by it, in a box that clips them
//! at the edges of the page. A turn of the wheel on a row, more to the side than up or down,
//! changes the offset of its table, and the editor draws again. Only the rows on the screen get
//! the new prop, thus only they draw again. A turn more up or down goes on to the list. The
//! offset stays from 0 to the width of the cells less the room on the page. When the caret goes
//! into a cell that the scroll hides, such as with Tab, the offset changes, thus the cell shows.
//! When an op removes a table, `show_edit` removes its offset.

use gpui_kit::ScrollEvent;
use mind_editor::{Table, table};

use super::{items::text_column, *};
use crate::theme::{BLOCK_INDENT, dp};

/// The width of the cells of a table with `values` and `columns` columns, in pixels at 100%
/// zoom.
pub(super) fn cells_width(values: Table, columns: usize) -> f32 {
    (0..columns).map(|column| values.width(column)).sum()
}

impl EditorView {
    /// The room on the page for the cells of a table at depth `depth`, at the size of a rem
    /// `rem`: the width of the text column, less the padding of the row and the indent. The
    /// `+` bar of a new column is in the margin at the right.
    pub(super) fn table_room(&self, depth: u8, rem: Pixels) -> Pixels {
        let (_, column) = text_column(self.list_width, rem);
        let indent = BLOCK_INDENT.to_pixels(rem) * f32::from(depth);
        (column - (BLOCK_PADDING_X * 2.).to_pixels(rem) - indent).max(Pixels::ZERO)
    }

    /// The largest scroll of a table at depth `depth`, whose cells are `width` pixels wide at
    /// 100% zoom: the part of the cells that the room on the page does not show.
    fn table_overflow(&self, depth: u8, width: f32, rem: Pixels) -> Pixels {
        (dp(width).to_pixels(rem) - self.table_room(depth, rem)).max(Pixels::ZERO)
    }

    /// The scroll of table `id` at depth `depth`, whose cells are `width` pixels wide at 100%
    /// zoom, in the limits of the table. A table that became narrower shows its right end.
    pub(super) fn table_offset(&self, id: BlockId, depth: u8, width: f32, rem: Pixels) -> Pixels {
        let offset = self.table_scroll.get(&id).copied().unwrap_or_default();
        offset.min(self.table_overflow(depth, width, rem))
    }

    /// Scrolls the table of cell `cell` to the side, thus the cell shows all of it, or its left
    /// part when it is wider than the room. Nothing changes when `cell` is not a cell, or when
    /// the cell already shows. Tab, the arrows, and a click put the caret into a cell with it.
    pub(super) fn reveal_cell(&mut self, cell: usize, cx: &App) {
        let document = self.note.read(cx).document();
        if !document.blocks()[cell].kind().is_cell() {
            return;
        }
        let Some(table) = table::table_of(document, cell) else {
            return;
        };
        let block = &document.blocks()[table];
        let Some(values) = block.kind().table() else {
            return;
        };
        let row = table::row_of(document, cell);
        let (column, columns) = (cell - row - 1, document.children_end(row) - row - 1);
        let (id, depth, rem) = (block.id(), block.depth(), Theme::global(cx).rem_size());
        let left = dp(cells_width(values, column)).to_pixels(rem);
        let right = left + dp(values.width(column)).to_pixels(rem);
        let old = self.table_offset(id, depth, cells_width(values, columns), rem);
        // First the right edge comes into the room, then the left edge, which wins.
        let new = old.max(right - self.table_room(depth, rem)).min(left);
        if new != old {
            self.table_scroll.insert(id, new);
        }
    }

    /// Scrolls the table of row `row` with the wheel `event`, when it turns more to the side
    /// than up or down. Else the list gets it.
    pub(super) fn scroll_table(
        &mut self,
        row: usize,
        event: &ScrollEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let delta = event.delta.pixel_delta(window.line_height());
        if delta.x.abs() <= delta.y.abs() {
            return;
        }
        cx.stop_propagation();
        let document = self.note.read(cx).document();
        let Some(of) = self.table_of_row(row, document) else {
            return;
        };
        let table = &document.blocks()[of.table];
        let (id, depth, rem) = (table.id(), table.depth(), window.rem_size());
        let old = self.table_offset(id, depth, of.width, rem);
        // The wheel gives a negative x to show more of the right side.
        let max = self.table_overflow(depth, of.width, rem);
        let new = (old - delta.x).clamp(Pixels::ZERO, max);
        if new != old {
            self.table_scroll.insert(id, new);
            cx.notify();
        }
    }
}
