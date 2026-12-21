//! What: This file is responsible for one row of a table in the editor. It gives the row the props
//! of its cells, and it draws the cells with their text, the selection, and the caret. On the
//! table under the pointer, it also draws the row handle, the column handles, and the `+` bars.
//! Why: a cell has no row of the list (decision 1 of Slice 5). The row of its table row draws it,
//! thus a key in a cell changes the props of one row, and GPUI draws only that row again. The
//! controls draw only on the table under the pointer, thus the other tables cost nothing more.
//! How: `table_row_props` reads the cells, the children of the row, and the widths and the
//! headers from the table block. The rows of one table ask for their table in turn in a frame,
//! thus `TableOfRows` keeps the last table, and only the first row of a frame walks back to it.
//! `BlockView::table_row` draws each cell in a `table_cell` box, as a block draws its text, and
//! puts the text layout of each cell in the layouts of the editor by the index of the cell. A
//! click and a drag in a cell go to the editor with the index of the cell (`text_mouse`), thus
//! the caret goes into the cell with the code of today. A move of the pointer in a cell tells the
//! editor its column, and a right-click opens the table menu of the cell, or of the row out of
//! the cells. A cell in the selected
//! range of cells has a tint, and its text shows no selection. The `+` bars keep
//! their space when they do not show, thus the rows do not move. The handles and the corner
//! handle carry a `DraggedTablePart`, thus a drag of one moves its row or column, or adds rows
//! and columns (`table_drag`). Each cell of the table under the pointer has a drag edge at its
//! right that sets the width of its column (`table_widths`). The cells, the `+` bars, and the
//! corner move left by the scroll of the table, in a box that clips them at the edges of the
//! page (`table_scroll`). The row handle is out of that box.
use gpui_kit::{Rgba, ScrollEvent};
use mind_editor::{
    Colour, Table,
    table::{self, TableAction, TablePart},
};

use super::{
    block_view::{BlockView, Shared},
    caret::caret_canvas,
    code_block::BlockStyles,
    kinds::KindStyle,
    table_drag::{DragPart, DraggedTablePart},
    table_scroll::cells_width,
    text_layout::BlockLayout,
    text_runs::{InlineCode, Over, over_highlight, styled_text},
    *,
};
use crate::{
    components::{
        table_cell::table_cell,
        table_controls::{add_bar, column_handle, corner_handle, row_handle},
    },
    theme::{Palette, RADIUS_SMALL, SPACE_XS, TABLE_BAR_HEIGHT, dp},
};

/// The table of the rows that a frame draws: the index of the table block, the end of its rows,
/// and its values.
#[derive(Clone, Copy)]
pub(super) struct TableOfRows {
    /// The index of the table block.
    pub table: usize,
    /// The index after the last cell of the table.
    end: usize,
    /// The widths and the headers of the table, with the width under the pointer during a
    /// drag of the edge of a column.
    values: Table,
    /// The width of the cells of a row, in pixels at 100% zoom.
    pub width: f32,
}

/// All that one cell shows.
#[derive(PartialEq)]
pub(super) struct CellProps {
    /// The index of the cell in the document.
    pub block: usize,
    /// The text of the cell.
    pub text: SharedString,
    /// The styles of the text.
    pub spans: Spans,
    /// The marked text or the selected text in the cell.
    pub over: Option<Over>,
    /// The offset of the caret when it is in the cell, and its side of a soft wrap.
    pub caret: Option<(usize, bool)>,
    /// True while the pointer is on a link in the cell.
    pub hand: bool,
    /// The inline code and the description of the styles, when the cell has styles.
    pub styles: Option<Shared<BlockStyles>>,
    /// The width of the column of the cell, in pixels at 100% zoom.
    pub width: f32,
    /// The fill of the cell.
    pub fill: Colour,
    /// True when the cell is in the selected range of cells.
    pub selected: bool,
}

/// All that a row of a table shows of its cells.
#[derive(PartialEq)]
pub(super) struct TableRowProps {
    /// The cells, from left to right.
    pub cells: Vec<CellProps>,
    /// True for the first row of the table, which draws the top line of the grid.
    pub first: bool,
    /// True when the row is the header row, with a gray fill.
    pub header_row: bool,
    /// True when the first column is a header, with a gray fill.
    pub header_column: bool,
    /// True for the last row of the table, which has the `+` bar of a new row below it.
    pub last: bool,
    /// The controls of the table under the pointer, or `None` when the pointer is not on the
    /// table.
    pub controls: Option<RowControls>,
    /// The table block, whose kind a drag of the edge of a column changes.
    pub table: BlockId,
    /// The horizontal scroll of the table: the cells move left by it.
    pub scroll: Pixels,
}

/// The controls that a row of the table under the pointer shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct RowControls {
    /// True when the pointer is on the row, thus it shows its handle.
    pub handle: bool,
    /// The column under the pointer, when this is the first row, which shows the column
    /// handles.
    pub column: Option<usize>,
}

impl EditorView {
    /// The props of the cells of block `row` when it is a row of a table, else `None`.
    pub(super) fn table_row_props(
        &self,
        row: usize,
        window: &Window,
        cx: &App,
    ) -> Option<TableRowProps> {
        let document = self.note.read(cx).document();
        if document.blocks()[row].kind() != BlockKind::TableRow {
            return None;
        }
        let of = self.table_of_row(row, document)?;
        // A range of cells shows as a tint on the cells, not as selected text.
        let range = self.selected_cells;
        let cells = (row + 1..document.children_end(row))
            .enumerate()
            .map(|(column, cell)| {
                let data = &document.blocks()[cell];
                CellProps {
                    block: cell,
                    text: SharedString::from(data.text().to_owned()),
                    spans: data.spans().clone(),
                    over: match range {
                        Some(_) => None,
                        None => self.over(cell, data.text().len()),
                    },
                    caret: self.caret_props(cell, window),
                    hand: self.links.hand(cell),
                    styles: self.block_styles(data).map(Shared),
                    width: of.values.width(column),
                    fill: data.kind().fill().unwrap_or_default(),
                    selected: range.is_some_and(|range| range.contains(row, cell)),
                }
            })
            .collect();
        let first = row == of.table + 1;
        let id = |block: usize| document.blocks()[block].id();
        let hover = self.table_hover.filter(|hover| hover.table == id(of.table));
        let depth = document.blocks()[of.table].depth();
        let scroll = self.table_offset(id(of.table), depth, of.width, window.rem_size());
        Some(TableRowProps {
            cells,
            first,
            header_row: first && of.values.header_row,
            header_column: of.values.header_column,
            last: document.children_end(row) == of.end,
            controls: hover.map(|hover| RowControls {
                handle: hover.row == Some(id(row)),
                column: hover.column.filter(|_| first),
            }),
            table: id(of.table),
            scroll,
        })
    }

    /// The table of row `row`: the table of the last row of this frame when it holds the row,
    /// else the table that `table::table_of` finds.
    pub(super) fn table_of_row(&self, row: usize, document: &Document) -> Option<TableOfRows> {
        let last = self.table_of_rows.get();
        if let Some(last) = last.filter(|last| (last.table + 1..last.end).contains(&row)) {
            return Some(last);
        }
        let table = table::table_of(document, row)?;
        let block = &document.blocks()[table];
        let values = self.resized(block.id(), block.kind()).table()?;
        let first = table::rows_of(document, table).next()?;
        let columns = document.children_end(first) - first - 1;
        let found = TableOfRows {
            table,
            end: document.children_end(table),
            values,
            width: cells_width(values, columns),
        };
        self.table_of_rows.set(Some(found));
        Some(found)
    }
}

impl BlockView {
    /// The cells of this row of a table, side by side, and the controls of the table under the
    /// pointer. Each cell puts its text layout in the layouts of the editor.
    pub(super) fn table_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let border = BORDER.to_pixels(window.rem_size());
        let style = KindStyle::of(BlockKind::CELL);
        let mut layouts = Vec::new();
        let mut row = div().flex();
        let Some(props) = self.props.table.as_ref() else {
            return row.into_any_element();
        };
        let row_block = self.props.block;
        let controls = props.controls;
        // The row handle is out of the box that clips the cells, thus it shows at the left of
        // the row, also while the table scrolls.
        let handle = controls.filter(|controls| controls.handle).map(|_| {
            let on_open = self.on_click(move |editor, window, cx| {
                editor.open_table_menu(TablePart::Row(row_block), window, cx);
            });
            let drag = self.table_drag(DragPart::Row(row_block));
            row_handle(row_block, on_open, drag, palette)
        });
        let edge_of = controls.map(|_| props.table);
        for (column, cell) in props.cells.iter().enumerate() {
            let none = InlineCode::default();
            let code = cell.styles.as_ref().map_or(&none, |styles| &styles.0.code);
            let over = over_highlight(&cell.over, palette.text_selection, border);
            let styled = styled_text(cell.text.clone(), &cell.spans, code, over, dark, border);
            let layout = BlockLayout::one(styled.layout().clone());
            let text = style
                .apply(div().w_full(), theme.fonts().heading)
                .child(styled)
                .when(cell.hand, |this| this.cursor_pointer())
                .when_some(cell.caret, |this, caret| {
                    this.child(self.cell_caret(layout.clone(), caret, palette.content_primary))
                });
            let header = props.header_row || (props.header_column && column == 0);
            let edges = (props.first, column == 0);
            let block = cell.block;
            let width = dp(cell.width);
            let handle = controls.is_some_and(|controls| controls.column == Some(column));
            let look = (header, cell.fill, dark);
            let cell_box = table_cell(block, width, edges, look, cell.selected, palette, text)
                .on_mouse_move(self.on(move |editor, _: &MouseMoveEvent, _, cx| {
                    editor.hover_table(Some(block), Some(column), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    self.on(move |editor, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        editor.open_table_menu(TablePart::Cell(block), window, cx);
                    }),
                )
                .when(handle, |this| {
                    let on_open = self.on_click(move |editor, window, cx| {
                        editor.open_table_menu(TablePart::Column(block), window, cx);
                    });
                    let drag = self.table_drag(DragPart::Column(block));
                    this.relative()
                        .child(column_handle(block, on_open, drag, palette))
                });
            let cell_box = match edge_of {
                Some(table) => self.with_column_edge(cell_box, block, (table, column)),
                None => cell_box,
            };
            row = row.child(
                self.text_mouse(block, cell_box)
                    .test_support()
                    .aria_label(cell.text.clone()),
            );
            layouts.push((block, layout));
        }
        let mut shared = self.layouts.borrow_mut();
        for (block, layout) in &layouts {
            shared.insert(*block, layout.clone());
        }
        drop(shared);
        self.cells = layouts;
        // A right-click on the row out of its cells opens the menu of the row. A cell stops
        // its own right-click.
        let row = row.child(self.add_column_bar(palette)).on_mouse_down(
            MouseButton::Right,
            self.on(move |editor, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                editor.open_table_menu(TablePart::Row(row_block), window, cx);
            }),
        );
        let props = self
            .props
            .table
            .as_ref()
            .expect("a row of a table has its props");
        // The cells, the `+` bars, and the corner move left by the scroll of the table. The box
        // around them clips them at the edges of the page, but not above and below, thus the
        // column handles show on the top line. The `+` bar of a new column is in the margin at
        // the right of the page.
        let cells = div()
            .flex_none()
            .flex()
            .flex_col()
            .relative()
            .left(-props.scroll)
            .child(row)
            .when(props.last, |this| this.child(self.add_row_bar(palette)));
        let clip = div()
            .id(("table-clip", row_block as u64))
            .flex_1()
            .min_w_0()
            .flex()
            .overflow_x_hidden()
            .mr(-(SPACE_XS + TABLE_BAR_HEIGHT))
            .on_scroll(self.on(move |editor, event: &ScrollEvent, window, cx| {
                editor.scroll_table(row_block, event, window, cx);
            }))
            .child(cells);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .children(handle)
            .child(clip)
            .into_any_element()
    }

    /// The `+` bar at the right of the row, which adds a column at the right of the table. Its
    /// space is always there, thus the row does not move when the bar shows. The first row
    /// shows the `+`, and the bars of all the rows make one bar.
    fn add_column_bar(&self, palette: &Palette) -> AnyElement {
        let props = self
            .props
            .table
            .as_ref()
            .expect("a row of a table has its props");
        let last_cell = props.cells.last().map(|cell| cell.block);
        let (Some(_), Some(cell)) = (props.controls, last_cell) else {
            return div()
                .flex_none()
                .ml(SPACE_XS)
                .w(TABLE_BAR_HEIGHT)
                .into_any_element();
        };
        let on_add = self.on_click(move |editor, window, cx| {
            let part = TablePart::Column(cell);
            editor.add_from_bar(part, TableAction::InsertRight, window, cx);
        });
        let id = ("table-add-column", self.props.block as u64);
        add_bar(id, props.first, on_add, palette)
            .ml(SPACE_XS)
            .w(TABLE_BAR_HEIGHT)
            .when(props.first, |this| this.rounded_t(RADIUS_SMALL))
            .when(props.last, |this| this.rounded_b(RADIUS_SMALL))
            .test_support()
            .aria_label("Add a column")
            .into_any_element()
    }

    /// The value that a drag of the handle of `part` carries.
    fn table_drag(&self, part: DragPart) -> DraggedTablePart {
        DraggedTablePart {
            view: self.editor_id,
            part,
        }
    }

    /// The `+` bar below the last row, which adds a row at the end of the table, and the corner
    /// handle at its right, under the `+` bar of a new column. Their space is always there, thus
    /// the rows below do not move when they show.
    fn add_row_bar(&self, palette: &Palette) -> AnyElement {
        let props = self
            .props
            .table
            .as_ref()
            .expect("a row of a table has its props");
        let width = props.cells.iter().map(|cell| cell.width).sum::<f32>();
        let row = self.props.block;
        let corner = props.controls.map(|_| {
            let drag = self.table_drag(DragPart::Corner(row));
            corner_handle(("table-corner", row as u64), drag, palette)
                .ml(SPACE_XS)
                .size(TABLE_BAR_HEIGHT)
                .test_support()
                .aria_label("Drag to add rows and columns")
        });
        let bar = match props.controls {
            Some(_) => {
                let on_add = self.on_click(move |editor, window, cx| {
                    let part = TablePart::Row(row);
                    editor.add_from_bar(part, TableAction::InsertBelow, window, cx);
                });
                let id = ("table-add-row", row as u64);
                add_bar(id, true, on_add, palette)
                    .size_full()
                    .rounded(RADIUS_SMALL)
                    .test_support()
                    .aria_label("Add a row")
                    .into_any_element()
            }
            None => div().into_any_element(),
        };
        let bar = div().w(dp(width)).h(TABLE_BAR_HEIGHT).flex().child(bar);
        div()
            .mt(SPACE_XS)
            .flex()
            .child(bar)
            .children(corner)
            .into_any_element()
    }

    /// The caret at `caret` in the text of a cell with `layout`, in `color`.
    fn cell_caret(
        &self,
        layout: BlockLayout,
        caret: (usize, bool),
        color: Rgba,
    ) -> impl IntoElement {
        let input = (self.editor.clone(), self.focus.clone());
        caret_canvas(layout, caret, input, self.caret_place.clone(), color)
    }
}
