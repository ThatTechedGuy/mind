//! What: This file is responsible for the parts of a table view of a database: a line of the table, the
//! name of a column, a cell, the header of a group, and the row that adds a row.
//! Why: these parts only draw what the container gives. The container keeps the rows, the selection,
//! and the widths of the columns.
//! How: functions that return GPUI elements. Each line is `TABLE_ROW_HEIGHT` high, also the header of a
//! group, because the list of the rows needs lines of one height. A cell has the width of its column.
//! A selected cell has the fill of selected text, and the cell with the keyboard has the focus ring.

use gpui_kit::{AnyElement, Div, ElementId, Rems, Stateful, assets::IconName, div, prelude::*};
use mind_core::{Direction, FieldKind};

use crate::{
    components::controls::{ControlStates as _, icon_button},
    theme::{
        BORDER, ICON_BUTTON, ICON_SIZE, Palette, SPACE, SPACE_XS, TABLE_ROW_HEIGHT, TEXT_SMALL,
        WEIGHT_MEDIUM,
    },
};

/// The icon of the fields of the kind `kind`.
pub fn kind_icon(kind: FieldKind) -> IconName {
    match kind {
        FieldKind::Title => IconName::FileText,
        FieldKind::Text => IconName::TextAlignStart,
        FieldKind::Number => IconName::Hash,
        FieldKind::Choice => IconName::CircleChevronDown,
        FieldKind::Choices => IconName::List,
        FieldKind::Date => IconName::CalendarDays,
        FieldKind::Checkbox => IconName::SquareCheck,
        FieldKind::Link => IconName::Link,
        FieldKind::Relation(_) => IconName::ArrowUpRight,
    }
}

/// A line of the table with a thin line under it. The caller adds its cells.
pub fn table_line(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .h(TABLE_ROW_HEIGHT)
        .flex()
        .items_center()
        .border_b(BORDER)
        .border_color(palette.divider)
}

/// The name of a column, `width` wide, with the icon of its kind, and an arrow when the view sorts by
/// it. The caller adds the click that opens the menu of the field, and the edge that sets the width.
pub fn column_header(
    id: impl Into<ElementId>,
    name: AnyElement,
    kind: FieldKind,
    sort: Option<Direction>,
    width: Rems,
    palette: &Palette,
) -> Stateful<Div> {
    let icon = |icon| div().flex_none().size(ICON_SIZE).child(icon);
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(width)
        .h_full()
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE_XS)
        .border_r(BORDER)
        .border_color(palette.divider)
        .text_color(palette.content_secondary)
        .control_states(palette)
        .child(icon(kind_icon(kind)))
        .child(div().min_w_0().flex_shrink_1().child(name))
        .children(sort.map(|direction| {
            icon(match direction {
                Direction::Ascending => IconName::ArrowUp,
                Direction::Descending => IconName::ArrowDown,
            })
        }))
}

/// How a cell shows the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// The cell is not selected.
    Plain,
    /// The cell is in the selected range.
    Selected,
    /// The keys go to this cell.
    Active,
}

/// The box of a cell, `width` wide. The caller adds the value or the input, and the clicks.
pub fn table_cell(
    id: impl Into<ElementId>,
    width: Rems,
    state: CellState,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(width)
        .h_full()
        .px(SPACE)
        .flex()
        .items_center()
        .border_r(BORDER)
        .border_color(palette.divider)
        .when(state == CellState::Selected, |cell| {
            cell.bg(palette.text_selection)
        })
        // The ring is over the lines of the cell and takes no room, thus the text does not move.
        .when(state == CellState::Active, |cell| {
            cell.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_2()
                    .border_color(palette.focus_ring),
            )
        })
}

/// The header of a group: the value of the group, the number of its rows, and a `+` that adds a row to
/// it.
pub fn group_header(
    id: impl Into<ElementId>,
    value: AnyElement,
    count: usize,
    add: impl IntoElement,
    palette: &Palette,
) -> Stateful<Div> {
    table_line(id, palette)
        .px(SPACE)
        .gap(SPACE)
        .font_weight(WEIGHT_MEDIUM)
        .child(value)
        .child(
            div()
                .text_size(TEXT_SMALL)
                .text_color(palette.content_tertiary)
                .child(count.to_string()),
        )
        .child(add)
}

/// The small `+` in the header of a group. The caller adds the click.
pub fn group_add(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    icon_button(id, IconName::Plus, ICON_BUTTON, palette)
}

/// The line of a table whose filters hide all the rows.
pub fn no_match_line(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    table_line(id, palette)
        .px(SPACE)
        .text_color(palette.content_tertiary)
        .child("No row passes the filters")
}

/// The last line of a table, which adds a row. The caller adds the click.
pub fn add_row_line(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    table_line(id, palette)
        .px(SPACE)
        .gap(SPACE_XS)
        .text_color(palette.content_tertiary)
        .control_states(palette)
        .child(div().flex_none().size(ICON_SIZE).child(IconName::Plus))
        .child("New row")
}
