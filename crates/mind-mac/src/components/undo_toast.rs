//! What: This file is responsible for the bar at the bottom of the window after a move of a
//! page or a move to the Trash. The bar shows what moved, such as "Moved to the Trash", and an
//! Undo button.
//! Why: one click in a menu moves a note to the Trash, and the Library can move all the selected
//! notes at once. A drag can drop a page at a wrong place. Undo takes the step back, as in
//! Notion and in Finder.
//! How: a component. The main window shows it for some seconds after the move, and gives it the
//! text and the callback of Undo.

use gpui_kit::{App, TestSupportExt as _, Window, div, prelude::*};

use crate::{
    components::OnClick,
    theme::{
        BORDER, CONTROL_HEIGHT, RADIUS_LARGE, RADIUS_SMALL, SPACE, SPACE_L, SPACE_M, SPACE_XL,
        Theme, WEIGHT_MEDIUM, modal_shadow,
    },
};

/// The bar of Undo.
#[derive(IntoElement)]
pub struct UndoToast {
    /// The text, such as "Moved 3 pages to the Trash".
    pub message: String,
    /// Takes the step back.
    pub on_undo: OnClick,
}

impl RenderOnce for UndoToast {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let on_undo = self.on_undo;
        // A row across the bottom of the window, with the bar in its middle.
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(SPACE_XL)
            .flex()
            .justify_center()
            .child(
                div()
                    .id("undo-toast")
                    // A click on the bar must not also reach the row under it.
                    .occlude()
                    .flex()
                    .items_center()
                    .gap(SPACE_M)
                    .pl(SPACE_L)
                    .pr(SPACE)
                    .py(SPACE)
                    .rounded(RADIUS_LARGE)
                    .border(BORDER)
                    .border_color(palette.border_primary)
                    .bg(palette.bg_elevated)
                    .shadow(modal_shadow())
                    .child(self.message.clone())
                    .child(
                        div()
                            .id("undo")
                            .h(CONTROL_HEIGHT)
                            .px(SPACE)
                            .flex()
                            .items_center()
                            .rounded(RADIUS_SMALL)
                            .font_weight(WEIGHT_MEDIUM)
                            .text_color(palette.accent)
                            .cursor_pointer()
                            .hover(|style| style.bg(palette.bg_hover))
                            .on_click(move |_, window, cx| on_undo(window, cx))
                            .child("Undo")
                            .test_support(),
                    )
                    .test_support()
                    .aria_label(self.message),
            )
    }
}
