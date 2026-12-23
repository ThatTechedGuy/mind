//! What: This file is responsible for one row of a list where the user picks a value, such as a choice of
//! a field or a page of a linked database.
//! Why: the lists of choices and of pages look the same as the menus of the app.
//! How: a function that returns a GPUI element. The active row has the hover fill, because Enter picks
//! it. A picked row has a check mark at its right end. The caller adds the click, and its own buttons.

use gpui_kit::{Div, ElementId, Stateful, assets::IconName, component::Icon, div, prelude::*};

use crate::theme::{ICON_SIZE, Palette, RADIUS_SMALL, ROW_HEIGHT, SPACE};

/// The hover group of a row, for the buttons that show only there.
pub const OPTION_GROUP: &str = "option-row";

/// A row that shows `value`. `active` is true for the row that Enter picks, and `picked` for a row whose
/// option is in the value.
pub fn option_row(
    id: impl Into<ElementId>,
    value: Div,
    active: bool,
    picked: bool,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.bg_hover;
    div()
        .id(id)
        .group(OPTION_GROUP)
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .cursor_pointer()
        .when(active, |row| row.bg(hover))
        .hover(move |style| style.bg(hover))
        .child(div().flex_1().min_w_0().flex().child(value))
        .children(picked.then(|| Icon::new(IconName::Check).flex_none().size(ICON_SIZE)))
}
