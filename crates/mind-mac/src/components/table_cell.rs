//! What: This file is responsible for the box of one cell of a table in a note. The box has the
//! width of its column, the lines of the grid, and the gray fill of a header.
//! Why: each cell of each row has the same look, from the design standard. The look has one
//! place, thus the later steps of the table, such as the column handles, use the same box.
//! How: one function. It gets the width, the edges that need a line, the header state, and the
//! text, and it returns the box. Each box draws the line at its right and at its bottom. The
//! first row also draws the top line, and the first column the left line, thus each line of the
//! grid is one pixel wide. The fill of a header is the gray fill of a callout (decision 6 of
//! Slice 5). The box has the id `("cell", block)`.

use gpui_kit::{Div, IntoElement, Rems, Stateful, div, prelude::*};
use mind_editor::Colour;

use crate::theme::{BORDER, CELL_PADDING, Palette, highlight_fill};

/// The box of cell `block`, `width` wide, around `text`. `(top, left)` are true for a cell of
/// the first row and of the first column. A `header` cell has a gray fill, in a dark theme for
/// `dark`.
pub fn table_cell(
    block: usize,
    width: Rems,
    (top, left): (bool, bool),
    (header, dark): (bool, bool),
    palette: &Palette,
    text: impl IntoElement,
) -> Stateful<Div> {
    let fill = header.then(|| highlight_fill(Colour::Gray, dark)).flatten();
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
}
