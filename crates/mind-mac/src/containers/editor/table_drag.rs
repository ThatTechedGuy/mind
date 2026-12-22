//! What: This file is responsible for the drags of a table in the editor. A drag of a row handle
//! moves the row, a drag of a column handle moves the column, and a drag of the corner handle adds
//! rows and columns.
//! Why: as in Notion, the user moves rows and columns and makes a table larger with the mouse
//! (step 5.6 of Slice 5). Each drag is one user action, thus one undo group and one save.
//! How: the handles start a GPUI drag that carries a `DraggedTablePart`, as the block handle does
//! with a `DraggedBlock`. The editor follows it with `on_drag_move`. A row drop lands in the gap
//! before the first row whose middle is below the pointer, and a column drop in the gap before
//! the first column whose middle is at the right of the pointer: `table::drop_gap` gives both.
//! The rows have the bounds of their items in the list. The columns have the widths of the
//! table from the left line of the table, which the drag finds one time from the text of a cell
//! that is on the screen. The drag keeps that line with no scroll, and takes the scroll of the
//! table away again in each frame, thus the drop follows a table that scrolls. The corner adds one row for each height of an empty row, and one
//! column for each width of a new column, that the pointer goes past the corner of the table
//! (`table::added`). A drag back takes away only what the same drag added. While the drag goes
//! on, only the drop line, or the new cells of the corner, and the pale moved row draw, and
//! only when the drop changes. At the mouse up, the rules in `mind_editor::table` give the ops,
//! and the editor does them as one undo group. A mouse up outside the editor cancels the drag.
//! A row drag and a corner drag scroll the page near its edges with `drag_scroll`. In a table
//! that scrolls to the side, the drop line and the new cells show only on the part of the table
//! that shows. A column drop at a gap that the scroll hides shows at the nearest edge.

use gpui_kit::{Div, DragMoveEvent, EntityId, MouseUpEvent, Stateful};
use mind_editor::{Table, table};

use super::{items::space_below, kinds::KindStyle, table_scroll::cells_width, *};
use crate::{
    components::{drop_line::drop_line, table_controls::new_cells},
    theme::{BLOCK_DROP_LINE, CELL_PADDING, SPACE_XS, TABLE_BAR_HEIGHT, dp},
};

/// The part of a table that a handle drags, by the index of its block when the handle drew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum DragPart {
    /// A row, by its row block.
    Row(usize),
    /// A column, by its cell in the first row.
    Column(usize),
    /// The corner of the table, by its last row block.
    Corner(usize),
}

/// The value that a drag of a handle of a table carries: the view and the part. Two views of one
/// note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy)]
pub(super) struct DraggedTablePart {
    /// The view of the handle.
    pub view: EntityId,
    /// The part that the handle drags.
    pub part: DragPart,
}

/// What a drag does to its table.
#[derive(Clone, Copy, PartialEq)]
enum Change {
    /// It moves the row at this place, from the top.
    Row(usize),
    /// It moves the column at this place, from the left.
    Column(usize),
    /// It adds rows and columns.
    Grow,
}

/// A drag of a part of a table, while it goes on.
pub(super) struct TableDrag {
    /// The part of the drag value. A new value starts a new drag.
    part: DragPart,
    /// The table block.
    table: BlockId,
    /// What the drag does.
    change: Change,
    /// The row block that moves, which is pale until the drop.
    row: Option<BlockId>,
    /// The x of the left line of the table when the table does not scroll.
    left: Pixels,
    /// The pointer now.
    pointer: Point<Pixels>,
    /// The gap of the drop of a row or a column, and 0. For the corner, the number of new rows
    /// and of new columns.
    aim: (usize, usize),
}

impl TableDrag {
    /// True when row block `block` moves with the drag.
    pub fn moves(&self, block: BlockId) -> bool {
        self.row == Some(block)
    }

    /// The y of the pointer when the drag scrolls the page near its edges. A column moves from
    /// left to right, thus its drag does not scroll.
    pub fn scroll_y(&self) -> Option<Pixels> {
        (!matches!(self.change, Change::Column(_))).then_some(self.pointer.y)
    }
}

/// The table of a drag, as the frame of the last layout shows it.
struct TableFrame {
    /// The row blocks, from the top.
    rows: Vec<usize>,
    /// The width of each column, in pixels, from the left.
    widths: Vec<Pixels>,
    /// The x of the left line of the table, with the scroll of the table.
    left: Pixels,
    /// The x of the left edge and of the right edge of the box that clips the cells: the part of
    /// the table that shows, with the margin of the `+` bar at its right.
    shown: (Pixels, Pixels),
}

impl TableFrame {
    /// The width of the table.
    fn width(&self) -> Pixels {
        self.widths
            .iter()
            .fold(Pixels::ZERO, |sum, &width| sum + width)
    }

    /// `bounds` cut at the left edge and at the right edge of the part of the table that shows,
    /// with `slack` more at each side. `None` when no part of them shows.
    fn clip(&self, bounds: Bounds<Pixels>, slack: Pixels) -> Option<Bounds<Pixels>> {
        let left = bounds.left().max(self.shown.0 - slack);
        let right = bounds.right().min(self.shown.1 + slack);
        (right > left).then(|| {
            let at = point(left, bounds.top());
            Bounds::new(at, size(right - left, bounds.size.height))
        })
    }
}

/// The steps of a drag of the corner at the size of a rem `rem`: the height of an empty row,
/// and the width of a new column. Each step adds one row or one column.
fn grow_steps(rem: Pixels) -> (Pixels, Pixels) {
    let row = KindStyle::of(BlockKind::CELL).line + CELL_PADDING * 2. + BORDER;
    let column = dp(f32::from(Table::NEW_WIDTH) * Table::WIDTH_STEP);
    (row.to_pixels(rem), column.to_pixels(rem))
}

impl EditorView {
    /// Adds the listeners of a drag of a handle of a table to the editor element. A mouse up in
    /// the editor drops the part, and a mouse up outside it cancels the drag.
    pub(super) fn follow_table_drag(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_drag_move(cx.listener(Self::drag_table_part))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.drop_table_part(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.table_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
    }

    /// Follows a drag of a handle of a table of this view to the pointer of `event`.
    fn drag_table_part(
        &mut self,
        event: &DragMoveEvent<DraggedTablePart>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dragged = *event.drag(cx);
        if dragged.view != cx.entity_id() {
            return;
        }
        let pointer = event.event.position;
        if self.table_drag.as_ref().map(|drag| drag.part) != Some(dragged.part) {
            let old = self.table_drag.take();
            self.table_drag = self.start_table_drag(dragged.part, pointer, window, cx);
            if old.is_some() || self.table_drag.is_some() {
                cx.notify();
            }
        }
        if let Some(drag) = &mut self.table_drag {
            drag.pointer = pointer;
        }
        self.aim_table_drag(window, cx);
    }

    /// A new drag of `part`, or `None` when the part is no longer in a table on the screen.
    fn start_table_drag(
        &self,
        part: DragPart,
        pointer: Point<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Option<TableDrag> {
        let document = self.note.read(cx).document();
        let blocks = document.blocks();
        // A cell of the part, which is on the screen because its handle is.
        let (row, cell) = match part {
            DragPart::Row(row) | DragPart::Corner(row) => (row, row + 1),
            DragPart::Column(cell) => (table::row_of(document, cell), cell),
        };
        let is_row = blocks.get(row)?.kind() == BlockKind::TableRow;
        if !is_row || !blocks.get(cell)?.kind().is_cell() {
            return None;
        }
        let table = table::table_of(document, row)?;
        let values = blocks[table].kind().table()?;
        let column = cell - row - 1;
        // The text of a cell starts after the padding, and after the left line in the first
        // column.
        let rem = window.rem_size();
        let text = caret_top(self.layouts.borrow().get(&cell)?, 0, false).x;
        let line = if column == 0 { BORDER } else { dp(0.) };
        let before: Pixels = (0..column)
            .map(|at| dp(values.width(at)).to_pixels(rem))
            .fold(Pixels::ZERO, |sum, width| sum + width);
        // The cells move left by the scroll of the table, and the drag keeps the left line of
        // the table with no scroll. Thus a scroll during the drag does not move the drop.
        let columns = document.children_end(row) - row - 1;
        let width = cells_width(values, columns);
        let scroll = self.table_offset(blocks[table].id(), blocks[table].depth(), width, rem);
        let left = text - (CELL_PADDING + line).to_pixels(rem) - before + scroll;
        let (change, aim) = match part {
            DragPart::Row(_) => {
                let from = table::rows_of(document, table).position(|at| at == row)?;
                (Change::Row(from), (from, 0))
            }
            DragPart::Column(_) => (Change::Column(column), (column, 0)),
            DragPart::Corner(_) => (Change::Grow, (0, 0)),
        };
        Some(TableDrag {
            part,
            table: blocks[table].id(),
            change,
            row: matches!(part, DragPart::Row(_)).then(|| blocks[row].id()),
            left,
            pointer,
            aim,
        })
    }

    /// The rows and the widths of the table of the drag, or `None` when it went.
    fn table_frame(&self, drag: &TableDrag, window: &Window, cx: &App) -> Option<TableFrame> {
        let document = self.note.read(cx).document();
        let table = document.index_of(drag.table)?;
        let values = document.blocks()[table].kind().table()?;
        let rows: Vec<usize> = table::rows_of(document, table).collect();
        let columns = document.children_end(rows[0]) - rows[0] - 1;
        let rem = window.rem_size();
        let widths = (0..columns)
            .map(|at| dp(values.width(at)).to_pixels(rem))
            .collect();
        let depth = document.blocks()[table].depth();
        let scroll = self.table_offset(drag.table, depth, cells_width(values, columns), rem);
        // The box that clips the cells starts at the left line of the table with no scroll.
        let bar = (SPACE_XS + TABLE_BAR_HEIGHT).to_pixels(rem);
        let right = drag.left + self.table_room(depth, rem) + bar;
        Some(TableFrame {
            rows,
            widths,
            left: drag.left - scroll,
            shown: (drag.left, right),
        })
    }

    /// The bounds of row block `row` on the screen, with no `+` bar and no space below the last
    /// row of a table. `Err(true)` when the row is above the screen, and `Err(false)` when it is
    /// below it.
    fn row_bounds(&self, row: usize, last: bool, window: &Window) -> Result<Bounds<Pixels>, bool> {
        let shown = self.shown.borrow();
        let item = shown.item(row);
        let Some(mut bounds) = self.list.bounds_for_item(item) else {
            return Err(item < self.list.logical_scroll_top().item_ix);
        };
        if last {
            let below = SPACE_XS + TABLE_BAR_HEIGHT + space_below(item, shown.len());
            bounds.size.height -= below.to_pixels(window.rem_size());
        }
        Ok(bounds)
    }

    /// Sets the drop of the drag from the pointer. It re-renders only when the drop changes.
    pub(super) fn aim_table_drag(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.table_drag else {
            return;
        };
        let Some(frame) = self.table_frame(drag, window, cx) else {
            self.table_drag = None;
            cx.notify();
            return;
        };
        let (pointer, rem) = (drag.pointer, window.rem_size());
        let last = frame.rows.len() - 1;
        let aim = match drag.change {
            Change::Row(_) => {
                let middles = frame.rows.iter().enumerate().map(|(at, &row)| {
                    match self.row_bounds(row, at == last, window) {
                        Ok(bounds) => f32::from(bounds.center().y),
                        Err(true) => f32::MIN,
                        Err(false) => f32::MAX,
                    }
                });
                (table::drop_gap(middles, f32::from(pointer.y)), 0)
            }
            Change::Column(_) => {
                let mut x = frame.left;
                let middles = frame.widths.iter().map(|&width| {
                    x += width;
                    f32::from(x - width / 2.)
                });
                (table::drop_gap(middles, f32::from(pointer.x)), 0)
            }
            Change::Grow => {
                // The corner stays where it was while the last row is not on the screen.
                let Ok(last) = self.row_bounds(frame.rows[last], true, window) else {
                    return;
                };
                let (row, column) = grow_steps(rem);
                let right = frame.left + frame.width();
                let rows = table::added(f32::from(pointer.y - last.bottom()), f32::from(row));
                let columns = table::added(f32::from(pointer.x - right), f32::from(column));
                (rows, columns)
            }
        };
        let Some(drag) = &mut self.table_drag else {
            return;
        };
        if drag.aim != aim {
            drag.aim = aim;
            cx.notify();
        }
    }

    /// Does the ops of the drop as one undo group: a row or a column moves to its gap, or the
    /// corner adds its rows and columns. The caret stays at its place in the text.
    fn drop_table_part(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.table_drag.take() else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let Some(table) = document.index_of(drag.table) else {
            return;
        };
        let ops = match drag.change {
            Change::Row(from) => table::move_row(document, table, from, drag.aim.0)
                .into_iter()
                .collect(),
            Change::Column(from) => {
                table::move_column(document, table, from, drag.aim.0).unwrap_or_default()
            }
            Change::Grow => table::grow(document, table, drag.aim),
        };
        if ops.is_empty() {
            return;
        }
        // The indexes of the selected blocks are wrong after the change.
        self.block_selection = None;
        let by = cx.entity_id();
        for op in ops {
            let block = self
                .note
                .update(cx, |note, cx| note.edit(op.clone(), by, cx));
            self.show_edit(&op, block, cx);
            let document = self.note.read(cx).document();
            self.selection = self.selection.map(|s| s.after(&op, block, document));
        }
    }

    /// The drop line of a drag of a row or a column, or the new cells of a drag of the corner.
    /// `None` when no drag goes on, or its place is not on the screen. The label of the drop
    /// line is its gap, and the label of the new cells is the size of the table at the drop.
    pub(super) fn table_drop_view(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let drag = self.table_drag.as_ref()?;
        let frame = self.table_frame(drag, window, cx)?;
        let palette = Theme::global(cx).palette();
        let thick = BLOCK_DROP_LINE.to_pixels(window.rem_size());
        // The editor is `relative`, and the list fills it, thus the list origin is its origin.
        let view = self.list.viewport_bounds();
        let width = frame.width();
        let last = frame.rows.len() - 1;
        let first = self.row_bounds(frame.rows[0], last == 0, window);
        let bottom = self.row_bounds(frame.rows[last], true, window);
        let top = first.map_or(view.top(), |bounds| bounds.top().max(view.top()));
        let bottom = bottom.map_or(view.bottom(), |bounds| bounds.bottom().min(view.bottom()));
        let gap = drag.aim.0;
        let bounds = match drag.change {
            Change::Row(_) => {
                let y = match frame.rows.get(gap) {
                    Some(&row) => self.row_bounds(row, gap == last, window).ok()?.top(),
                    None => self
                        .row_bounds(frame.rows[last], true, window)
                        .ok()?
                        .bottom(),
                };
                Bounds::new(point(frame.left, y - thick / 2.), size(width, thick))
            }
            Change::Column(_) => {
                let before = frame.widths[..gap].iter().fold(Pixels::ZERO, |s, &w| s + w);
                // A gap that the scroll hides shows at the nearest edge of the part that shows.
                let x = (frame.left + before).max(frame.shown.0).min(frame.shown.1);
                let at = point(x - thick / 2., top);
                Bounds::new(at, size(thick, (bottom - top).max(Pixels::ZERO)))
            }
            Change::Grow => {
                let (rows, columns) = drag.aim;
                let (row, column) = grow_steps(window.rem_size());
                let right = frame.left + width;
                let shift = |bounds: Bounds<Pixels>| Bounds {
                    origin: bounds.origin - view.origin,
                    size: bounds.size,
                };
                let new_columns = (columns > 0).then(|| {
                    let at = point(right, top);
                    Bounds::new(at, size(column * columns as f32, bottom - top))
                });
                let new_rows = (rows > 0).then(|| {
                    let at = point(frame.left, bottom);
                    let wide = width + column * columns as f32;
                    Bounds::new(at, size(wide, row * rows as f32))
                });
                // The new cells show only on the part of the table that shows.
                let shown = |bounds: Option<_>| bounds.and_then(|b| frame.clip(b, Pixels::ZERO));
                let new = (shown(new_columns).map(shift), shown(new_rows).map(shift));
                let total = (frame.rows.len() + rows, frame.widths.len() + columns);
                let label = format!("{} × {}", total.0, total.1);
                return Some(new_cells(new, label.into(), palette));
            }
        };
        // The line shows only on the part of the table that shows. A line on the edge keeps
        // all its width.
        let bounds = frame.clip(bounds, thick / 2.)?;
        let bounds = Bounds {
            origin: bounds.origin - view.origin,
            size: bounds.size,
        };
        Some(drop_line(
            "table-drop-line",
            bounds,
            gap.to_string(),
            palette,
        ))
    }
}
