//! What: This file is responsible for one row of a table in the editor. It gives the row the props
//! of its cells, and it draws the cells with their text, the selection, and the caret.
//! Why: a cell has no row of the list (decision 1 of Slice 5). The row of its table row draws it,
//! thus a key in a cell changes the props of one row, and GPUI draws only that row again.
//! How: `table_row_props` reads the cells, the children of the row, and the widths and the
//! headers from the table block. The rows of one table ask for their table in turn in a frame,
//! thus `TableOfRows` keeps the last table, and only the first row of a frame walks back to it.
//! `BlockView::table_row` draws each cell in a `table_cell` box, as a block draws its text, and
//! puts the text layout of each cell in the layouts of the editor by the index of the cell. A
//! click and a drag in a cell go to the editor with the index of the cell (`text_mouse`), thus
//! the caret goes into the cell with the code of today.

use gpui_kit::Rgba;
use mind_editor::{Table, table};

use super::{
    block_view::{BlockView, Shared},
    caret::caret_canvas,
    code_block::BlockStyles,
    kinds::KindStyle,
    text_layout::BlockLayout,
    text_runs::{InlineCode, Over, over_highlight, styled_text},
    *,
};
use crate::{components::table_cell::table_cell, theme::dp};

/// The table of the rows that a frame draws: the index of the table block, the end of its rows,
/// and its values.
#[derive(Clone, Copy)]
pub(super) struct TableOfRows {
    /// The index of the table block.
    table: usize,
    /// The index after the last cell of the table.
    end: usize,
    /// The widths and the headers of the table.
    values: Table,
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
        let cells = (row + 1..document.children_end(row))
            .enumerate()
            .map(|(column, cell)| {
                let data = &document.blocks()[cell];
                CellProps {
                    block: cell,
                    text: SharedString::from(data.text().to_owned()),
                    spans: data.spans().clone(),
                    over: self.over(cell, data.text().len()),
                    caret: self.caret_props(cell, window),
                    hand: self.links.hand(cell),
                    styles: self.block_styles(data).map(Shared),
                    width: of.values.width(column),
                }
            })
            .collect();
        let first = row == of.table + 1;
        Some(TableRowProps {
            cells,
            first,
            header_row: first && of.values.header_row,
            header_column: of.values.header_column,
        })
    }

    /// The table of row `row`: the table of the last row of this frame when it holds the row,
    /// else the table that `table::table_of` finds.
    fn table_of_row(&self, row: usize, document: &Document) -> Option<TableOfRows> {
        let last = self.table_of_rows.get();
        if let Some(last) = last.filter(|last| (last.table + 1..last.end).contains(&row)) {
            return Some(last);
        }
        let table = table::table_of(document, row)?;
        let found = TableOfRows {
            table,
            end: document.children_end(table),
            values: document.blocks()[table].kind().table()?,
        };
        self.table_of_rows.set(Some(found));
        Some(found)
    }
}

impl BlockView {
    /// The cells of this row of a table, side by side. Each cell puts its text layout in the
    /// layouts of the editor.
    pub(super) fn table_row(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let border = BORDER.to_pixels(window.rem_size());
        let style = KindStyle::of(BlockKind::TableCell);
        let mut layouts = Vec::new();
        let mut row = div().flex();
        let Some(props) = self.props.table.as_ref() else {
            return row.into_any_element();
        };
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
            let cell_box = table_cell(block, width, edges, (header, dark), palette, text);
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
        row.into_any_element()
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
