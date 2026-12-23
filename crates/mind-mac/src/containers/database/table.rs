//! What: This file is responsible for the table view of a database. The table has the names of the
//! columns, the groups, the rows, and the line that adds a row.
//! Why: a table is the first view of each database, and it can have 10,000 rows and many columns.
//! How: the names of the columns stay at the top, and a `uniform_list` under them asks for the lines on
//! the screen only. The two are in one box as wide as all the columns, and that box scrolls to the side
//! in the room of the page, thus the columns and their names always line up. The parts that draw are in
//! `components::database_table`.

use std::{ops::Range, rc::Rc};

use gpui_kit::{
    Axis, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Rems, Stateful,
    assets::IconName, component::scroll::Scrollbar, uniform_list,
};
use mind_core::{FieldKind, PageTree};

use super::{
    cells::{cell_of, group_of},
    editing::AskFor,
    grid::SelectedCells,
    menus::KindFor,
    rows::{linked_pages, web_address},
    *,
};
use crate::{
    components::{
        controls::{ShowOnHover as _, icon_button},
        database_cell::cell_content,
        database_table::{
            CellState, add_row_line, column_header, group_add, group_header, table_cell, table_line,
        },
        resize_edge::with_trailing_edge,
        shown_title,
    },
    containers::value_editor::ValueOf,
    theme::{COLUMN_MIN_WIDTH, COLUMN_WIDTH, ICON_BUTTON, REM_SIZE, TABLE_ROW_HEIGHT, dp},
};

/// The value that a drag of the edge of a column carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ColumnEdge(FieldId);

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
                // The column follows the drag of its edge, which saves only at its end.
                let dragged = self.column_drag.filter(|(id, _)| *id == field.id);
                let width = dragged
                    .map(|(_, width)| width)
                    .or_else(|| settings.width(field.id))
                    .map_or(COLUMN_WIDTH, dp);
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
            .fold(TABLE_ROW_HEIGHT, |width, (_, column)| width + *column);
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
        self.listen_keys(table, cx)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_column_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_column_drag(cx)),
            )
            .test_support()
    }

    /// Follows the drag of the edge of the column `field` to the width `width`.
    fn drag_column(
        &mut self,
        field: FieldId,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let rems = f32::from(width) / f32::from(window.rem_size());
        let width = (rems * f32::from(REM_SIZE)).max(COLUMN_MIN_WIDTH.0 * f32::from(REM_SIZE));
        if self.column_drag != Some((field, width)) {
            self.column_drag = Some((field, width));
            cx.notify();
        }
    }

    /// Ends the drag of the edge of a column, and saves the width in one step that Undo takes back.
    fn end_column_drag(&mut self, cx: &mut Context<Self>) {
        if let Some((field, width)) = self.column_drag.take() {
            self.change_view(cx, |view| view.settings.set_width(field, width));
            cx.notify();
        }
    }

    /// The names of the columns, and the button that adds a field. A click on a name opens the menu of
    /// its field.
    fn header(&self, columns: &Columns, cx: &Context<Self>) -> Stateful<Div> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let sorts = &self.view(content).settings.sorts;
        table_line("database-header", palette)
            .flex_none()
            .children(columns.iter().enumerate().map(|(index, (field, width))| {
                let sort = sorts.iter().find(|sort| sort.field == field.id);
                let (id, view) = (field.id, cx.weak_entity());
                let name = match &self.ask {
                    Some(ask) if ask.what == AskFor::FieldName(id) => self.name_input(ask, cx),
                    _ => div()
                        .truncate()
                        .child(field.name.clone())
                        .into_any_element(),
                };
                let header = column_header(
                    ("database-column", index as u64),
                    name,
                    field.kind,
                    sort.map(|sort| sort.direction),
                    *width,
                    palette,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_field_menu(id, window, cx);
                }));
                with_trailing_edge(
                    header,
                    ("database-column-edge", index as u64),
                    Axis::Horizontal,
                    ColumnEdge(id),
                    Rc::new(move |width, window, cx| {
                        let _ = view.update(cx, |this, cx| this.drag_column(id, width, window, cx));
                    }),
                )
                .test_support()
                .aria_label(field.name.clone())
            }))
            .child(
                icon_button(
                    "database-add-field",
                    IconName::Plus,
                    TABLE_ROW_HEIGHT,
                    palette,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_kind_menu(KindFor::NewField, window, cx);
                }))
                .test_support()
                .aria_label("Add a field"),
            )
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
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.add_row(group, window, cx)),
                    )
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
        let editor = self.editor_of(ValueOf::Row(row), field.id);
        let editing = editor.is_some();
        let value = match editor {
            Some(editor) => Some(editor.into_any_element()),
            None => {
                cell_of(content, tree, row, field).map(|value| cell_content(value, palette, dark))
            }
        };
        let open = (!editing)
            .then(|| self.open_button(place, cell, kind, group, cx))
            .flatten();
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
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                window.prevent_default();
                this.open_row_menu(cell, window, cx);
            }),
        )
        .children(value)
        .children(open)
        .test_support()
        .aria_label(label)
        .aria_selected(state != CellState::Plain)
        .into_any_element()
    }

    /// The button that shows on hover at the end of a cell: it opens the row of a title, the pages of a
    /// link to pages, or the address of a web link. `None` when the cell has nothing to open.
    fn open_button(
        &self,
        place: (usize, usize),
        cell: CellId,
        kind: FieldKind,
        group: &SharedString,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let palette = Theme::global(cx).palette();
        let content = self.database.read(cx).content();
        let (icon, label) = match kind {
            FieldKind::Title => (IconName::Maximize2, "Open the row as a page"),
            FieldKind::Link => {
                web_address(content, cell)?;
                (IconName::ArrowUpRight, "Open the link")
            }
            FieldKind::Relation(_) => {
                let tree = self.library.read(cx).tree();
                linked_pages(content, tree, cell).next()?;
                (IconName::ArrowUpRight, "Open the page")
            }
            FieldKind::Text
            | FieldKind::Number
            | FieldKind::Choice
            | FieldKind::Choices
            | FieldKind::Date
            | FieldKind::Checkbox => return None,
        };
        let id = SharedString::from(format!("database-open-{}-{}", place.0, place.1));
        let button = icon_button(id, icon, ICON_BUTTON, palette)
            .show_on_hover(group.clone())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| match kind {
                FieldKind::Title => this.open_row(cell.0, cx),
                FieldKind::Link => {
                    if let Some(address) = web_address(this.database.read(cx).content(), cell) {
                        cx.open_url(&address);
                    }
                }
                _ => this.open_linked(cell, window, cx),
            }))
            .test_support()
            .aria_label(label);
        Some(div().flex_1().flex().justify_end().child(button))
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
            .on_click(cx.listener(move |this, _, window, cx| this.add_row(group, window, cx)))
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
