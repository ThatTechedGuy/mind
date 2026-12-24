//! What: This file is responsible for the mark of a block that an assistant changed. The mark is a thin
//! bar at the left of the block.
//! Why: as the change bars of other editors, it shows the change, does not move the text, and does not
//! look like a selection.
//! How: one function. The bar fills the height of the row of the block, and the row is its frame. It is
//! between the block handle and the text, thus the two do not cover each other.

use gpui_kit::{AnyElement, SharedString, TestSupportExt as _, div, prelude::*};

use crate::theme::{CHANGE_BAR_WIDTH, Palette, RADIUS_FULL, SPACE_XS};

/// The bar of block `block`, which the assistant `author` changed.
pub fn change_bar(block: usize, author: &SharedString, palette: &Palette) -> AnyElement {
    div()
        .id(("change-bar", block as u64))
        .absolute()
        .top_0()
        .bottom_0()
        .left(-SPACE_XS)
        .w(CHANGE_BAR_WIDTH)
        .rounded(RADIUS_FULL)
        .bg(palette.accent)
        .test_support()
        .aria_label(format!("Changed by {author}"))
        .into_any_element()
}
