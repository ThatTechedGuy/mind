//! What: This file is responsible for the box of one cell of a table in a note. The box has the
//! width of its column, the lines of the grid, its fill or the gray fill of a header, and the
//! tint of a selected cell.
//! Why: each cell of each row has the same look, from the design standard. The look has one
//! place, thus the later steps of the table, such as the column handles, use the same box.
//! How: one function. It gets the width, the edges that need a line, the header state, the fill,
//! the selected state, and the text, and it returns the box. Each box draws the line at its right
//! and at its bottom. The first row also draws the top line, and the first column the left line,
//! thus each line of the grid is one pixel wide. A fill is a fill of a callout (decision 10 of
//! Slice 5), and a header with no fill has the gray fill (decision 6). A selected cell has the
//! colour of selected text over its fill. The box has the id `("cell", block)`.

use gpui_kit::{Div, IntoElement, Rems, Stateful, div, prelude::*};
use mind_editor::Colour;

use crate::theme::{BORDER, CELL_PADDING, Palette, highlight_fill};

/// The box of cell `block`, `width` wide, around `text`. `(top, left)` are true for a cell of
/// the first row and of the first column. The cell has the fill `fill`, or a gray fill when it
/// is a `header` with no fill, in a dark theme for `dark`. A `selected` cell has a tint.
pub fn table_cell(
    block: usize,
    width: Rems,
    (top, left): (bool, bool),
    (header, fill, dark): (bool, Colour, bool),
    selected: bool,
    palette: &Palette,
    text: impl IntoElement,
) -> Stateful<Div> {
    let fill = match (fill, header) {
        (Colour::Default, true) => Colour::Gray,
        (fill, _) => fill,
    };
    let fill = highlight_fill(fill, dark);
    div()
        .id(("cell", block as u64))
        .flex_none()
        .w(width)
        .p(CELL_PADDING)
        .border_color(palette.divider)
        .border_r(BORDER)
        .border_b(BORDER)
        .when(top, |this| this.border_t(BORDER))
        .when(left, |this| this.border_l(BORDER))
        .when_some(fill, |this, fill| this.bg(fill))
        .child(text)
        .when(selected, |this| {
            let tint = div().absolute().inset_0().bg(palette.text_selection);
            this.relative().child(tint)
        })
}
