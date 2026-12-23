//! What: This file is responsible for the table view of a database. The table has the names of the
//! columns, the groups, the rows, and the line that adds a row.
//! Why: a table is the first view of each database, and it can have 10,000 rows and many columns.
//! How: the names of the columns stay at the top, and a `uniform_list` under them asks for the lines on
//! the screen only. The two are in one box as wide as all the columns, and that box scrolls to the side
//! in the room of the page, thus the columns and their names always line up. The parts that draw are in
//! `components::database_table`.

use std::ops::Range;

use gpui_kit::{
    Div, MouseButton, MouseDownEvent, MouseMoveEvent, Rems, Stateful, assets::IconName,
    component::scroll::Scrollbar, uniform_list,
};
use mind_core::{FieldKind, PageTree};

use super::{
    cells::{cell_of, group_of},
    grid::SelectedCells,
    *,
};
use crate::{
    components::{
        controls::{ShowOnHover as _, icon_button},
        database_cell::cell_content,
        database_table::{
            CellState, add_row_line, column_header, group_add, group_header, table_cell, table_line,
        },
        shown_title,
    },
    theme::{COLUMN_WIDTH, ICON_BUTTON, dp},
};

/// The columns of the table for one frame: each field with its width.
type Columns = Vec<(Field, Rems)>;

impl DatabaseView {
    /// The columns of the view that shows.
    pub(super) fn columns(&self, cx: &App) -> Columns {
        let content = self.database.read(cx).content();
        let settings = &self.view(content).settings;
        self.fields(cx)
            .into_iter()
            .map(|field| {
                let width = settings.width(field.id).map_or(COLUMN_WIDTH, dp);
                (field, width)
            })
            .collect()
    }

    /// The table.
    pub(super) fn table(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let columns = self.columns(cx);
        let width = columns
            .iter()
            .fold(dp(0.), |width, (_, column)| width + *column);
        let header = self.header(&columns, cx);
        let fields: Vec<Field> = columns.iter().map(|(field, _)| field.clone()).collect();
        // One search for the selected cells in each frame, and not one for each row.
        let selected = self.selected(&fields);
        let table = div()
            .id("database-table")
            .flex_1()
            .min_h_0()
            .relative()
            .child(
                div()
                    .id("database-columns")
                    .size_full()
                    // A turn of the wheel up or down goes to the rows.
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.side_scroll)
                    .child(
                        div()
                            .w(width)
                            .min_w_full()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(header)
                            .child(
                                uniform_list(
                                    "database-rows",
                                    self.lines.len(),
                                    cx.processor(move |this, range: Range<usize>, _, cx| {
                                        this.line_elements(range, &columns, selected.as_ref(), cx)
                                    }),
                                )
                                .track_scroll(&self.scroll)
                                .flex_1()
                                .min_h_0(),
                            ),
                    ),
            )
            .child(Scrollbar::vertical(&self.scroll))
            .child(Scrollbar::horizontal(&self.side_scroll));
        self.listen_keys(table, cx).test_support()
    }

    /// The names of the columns.
    fn header(&self, columns: &Columns, cx: &App) -> Stateful<Div> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let sorts = &self.view(content).settings.sorts;
        table_line("database-header", palette)
            .flex_none()
            .children(columns.iter().enumerate().map(|(index, (field, width))| {
                let sort = sorts.iter().find(|sort| sort.field == field.id);
                column_header(
                    ("database-column", index as u64),
                    field.name.clone().into(),
                    field.kind,
                    sort.map(|sort| sort.direction),
                    *width,
                    palette,
                )
                .test_support()
                .aria_label(field.name.clone())
            }))
    }

    /// Draws the lines in `range`. The list calls it only for the lines on the screen.
    fn line_elements(
        &self,
        range: Range<usize>,
        columns: &Columns,
        selected: Option<&SelectedCells>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        range
            .filter_map(|index| Some((index, *self.lines.get(index)?)))
            .map(|(index, line)| match line {
                Line::Row(row) => self.row_element(index, row, columns, selected, cx),
                Line::Group(group) => self.group_element(group, cx),
                Line::Add(group) => add_row_line("database-add-row", Theme::global(cx).palette())
                    .on_click(cx.listener(move |this, _, _, cx| this.add_row(group, cx)))
                    .test_support()
                    .into_any_element(),
            })
            .collect()
    }

    /// The row `row`, which is line `index` of the table.
    fn row_element(
        &self,
        index: usize,
        row: PageId,
        columns: &Columns,
        selected: Option<&SelectedCells>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = Theme::global(cx).palette();
        let group = SharedString::from(format!("database-row-{index}"));
        let cells: Vec<AnyElement> = columns
            .iter()
            .enumerate()
            .map(|(column, (field, width))| {
                let state = match selected {
                    Some(cells) if cells.active == (index, column) => CellState::Active,
                    Some(cells)
                        if cells.lines.contains(&index) && cells.columns.contains(&column) =>
                    {
                        CellState::Selected
                    }
                    _ => CellState::Plain,
                };
                self.cell_element((index, column), (row, field), *width, state, &group, cx)
            })
            .collect();
        let title = self
            .library
            .read(cx)
            .page(row)
            .map_or("", |page| page.title());
        table_line(("database-row", index as u64), palette)
            .group(group)
            .children(cells)
            .test_support()
            .aria_label(shown_title(title).to_owned())
            .into_any_element()
    }

    /// The cell of `field` on the row `row`, at the line and the column `place`. A press selects it, a
    /// drag selects more cells, and a double-click opens its edit. A click on a checkbox changes it.
    fn cell_element(
        &self,
        place: (usize, usize),
        (row, field): (PageId, &Field),
        width: Rems,
        state: CellState,
        group: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let (cell, kind) = ((row, field.id), field.kind);
        let content = self.database.read(cx).content();
        let tree: &PageTree = self.library.read(cx).tree();
        let label = content.text(tree, row, field);
        let editing = self.edits(cell);
        let value = match editing {
            true => self.edit_view(cx),
            false => {
                cell_of(content, tree, row, field).map(|value| cell_content(value, palette, dark))
            }
        };
        let open = (kind == FieldKind::Title && !editing).then(|| {
            div().flex_1().flex().justify_end().child(
                icon_button(
                    ("database-row-open", place.0 as u64),
                    IconName::Maximize2,
                    ICON_BUTTON,
                    palette,
                )
                .show_on_hover(group.clone())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, _, cx| this.open_row(row, cx)))
                .test_support()
                .aria_label("Open the row as a page"),
            )
        });
        table_cell(
            SharedString::from(format!("database-cell-{}-{}", place.0, place.1)),
            width,
            state,
            palette,
        )
        // The input of the edit keeps its own mouse.
        .when(!editing, |this| {
            this.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // The table takes the focus from the press, and not the parts around it.
                    window.prevent_default();
                    this.select(cell, event.modifiers.shift, window, cx);
                    match (kind, event.click_count) {
                        (FieldKind::Checkbox, _) if !event.modifiers.shift => {
                            this.toggle_checkbox(cell, cx);
                        }
                        (_, 2) => this.open_cell(cell, None, window, cx),
                        _ => {}
                    }
                }),
            )
            .on_mouse_move(cx.listener(
                move |this, event: &MouseMoveEvent, window, cx| {
                    let drags = event.pressed_button == Some(MouseButton::Left)
                        && this.focus.is_focused(window);
                    if drags && this.selection.is_some_and(|(_, head)| head != cell) {
                        this.select(cell, true, window, cx);
                    }
                },
            ))
        })
        .children(value)
        .children(open)
        .test_support()
        .aria_label(label)
        .aria_selected(state != CellState::Plain)
        .into_any_element()
    }

    /// The header of the group at `group`.
    fn group_element(&self, group: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = Theme::global(cx);
        let (palette, dark) = (theme.palette(), theme.is_dark());
        let content = self.database.read(cx).content();
        let (rows, Some(field)) = (&self.groups[group], content.group_field(self.view(content)))
        else {
            return div().into_any_element();
        };
        let tree = self.library.read(cx).tree();
        let value = group_of(content, tree, field, rows.value.as_ref());
        let label = rows
            .value
            .as_ref()
            .map_or_else(String::new, |value| content.value_text(tree, value));
        let add = group_add(("database-group-add", group as u64), palette)
            .on_click(cx.listener(move |this, _, _, cx| this.add_row(group, cx)))
            .test_support()
            .aria_label("Add a row to the group");
        group_header(
            ("database-group", group as u64),
            cell_content(value, palette, dark),
            rows.rows.len(),
            add,
            palette,
        )
        .test_support()
        .aria_label(label)
        .into_any_element()
    }
}
