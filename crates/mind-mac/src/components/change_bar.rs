//! What: This file is responsible for the mark of a block that changed outside of this view: a block that an
//! assistant changed, or a line that has both versions of the same words after a merge of sync. The mark
//! is a thin bar at the left of the block.
//! Why: as the change bars of other editors, it shows the change, does not move the text, and does not
//! look like a selection. The colour tells the kind of the change.
//! How: one function. The bar fills the height of the row of the block, and the row is its frame. It is
//! between the block handle and the text, thus the two do not cover each other.

use gpui_kit::{AnyElement, Rgba, SharedString, TestSupportExt as _, div, prelude::*};

use crate::theme::{CHANGE_BAR_WIDTH, RADIUS_FULL, SPACE_XS};

/// The bar of a block: what it tells, and its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeBar {
    /// What changed, for VoiceOver, such as "Changed by Claude Code".
    pub label: SharedString,
    /// The colour of the bar.
    pub colour: Rgba,
}

/// The bar `bar` of block `block`.
pub fn change_bar(block: usize, bar: &ChangeBar) -> AnyElement {
    div()
        .id(("change-bar", block as u64))
        .absolute()
        .top_0()
        .bottom_0()
        .left(-SPACE_XS)
        .w(CHANGE_BAR_WIDTH)
        .rounded(RADIUS_FULL)
        .bg(bar.colour)
        .test_support()
        .aria_label(bar.label.clone())
        .into_any_element()
}
