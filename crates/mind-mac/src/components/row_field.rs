//! What: This file is responsible for one field of a row that is open as a page: its icon, its name, and its
//! value.
//! Why: as in Notion, the fields are under the title of the page, one on each line.
//! How: functions that return GPUI elements. The names have one width, thus the values line up. The
//! caller adds the value or its editor, and the clicks.

use gpui_kit::{AnyElement, Div, ElementId, SharedString, Stateful, div, prelude::*};
use mind_core::FieldKind;

use crate::{
    components::{controls::ControlStates as _, database_table::kind_icon},
    theme::{FIELD_NAME_WIDTH, ICON_SIZE, Palette, RADIUS_SMALL, SPACE, TABLE_ROW_HEIGHT},
};

/// The line of a field with the name `name`, the type `kind`, and the value box `value`.
pub fn field_line(
    name: SharedString,
    kind: FieldKind,
    value: impl IntoElement,
    palette: &Palette,
) -> Div {
    div()
        .w_full()
        .h(TABLE_ROW_HEIGHT)
        .flex()
        .items_center()
        .child(
            div()
                .flex_none()
                .w(FIELD_NAME_WIDTH)
                .pr(SPACE)
                .flex()
                .items_center()
                .gap(SPACE)
                .text_color(palette.content_secondary)
                .child(div().flex_none().size(ICON_SIZE).child(kind_icon(kind)))
                .child(div().min_w_0().truncate().child(name)),
        )
        .child(value)
}

/// The box of the value `value` of a field, or of "Empty" for `None`. `active` is true for the field with
/// the keys.
pub fn field_value(
    id: impl Into<ElementId>,
    value: Option<AnyElement>,
    active: bool,
    palette: &Palette,
) -> Stateful<Div> {
    let empty = value.is_none();
    div()
        .id(id)
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .control_states(palette)
        .when(empty, |this| {
            this.text_color(palette.content_tertiary).child("Empty")
        })
        .children(value)
        // The ring takes no room, thus the value does not move.
        .when(active, |this| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(RADIUS_SMALL)
                    .border_2()
                    .border_color(palette.focus_ring),
            )
        })
}

/// The title `title` of a page that a value links to. The caller adds the click that opens it.
pub fn page_link(
    id: impl Into<ElementId>,
    title: SharedString,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.bg_hover;
    div()
        .id(id)
        .flex_none()
        .underline()
        .text_decoration_color(palette.content_tertiary)
        .rounded(RADIUS_SMALL)
        .hover(move |style| style.bg(hover))
        .child(title)
}
