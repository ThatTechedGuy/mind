//! What: This file is responsible for the drawing of the caret in the text of a block or of a cell
//! of a table. It also gives the text input of macOS to the editor there.
//! Why: a block and a cell draw their text in the same way, and the caret must paint after the
//! text has its layout of this frame. One function keeps the two the same.
//! How: a canvas of no size after the text. Its layout step finds the place of the caret in the
//! text layout and puts it in the cell of the editor, thus the editor can scroll the caret onto
//! the screen. Its paint step paints the caret and registers the text input of the editor.

use gpui_kit::{Rgba, WeakEntity};

use super::{
    text_layout::{BlockLayout, PlaceCell},
    *,
};

/// The caret at byte `offset` of the text with `layout`, at the end of the upper line of a soft
/// wrap for `upstream`, in `color`. It puts its place in `caret_place`, and gives the text input
/// of macOS to `editor` while `focus` has the keyboard focus.
pub(super) fn caret_canvas(
    layout: BlockLayout,
    (offset, upstream): (usize, bool),
    (editor, focus): (WeakEntity<EditorView>, FocusHandle),
    caret_place: PlaceCell,
    color: Rgba,
) -> impl IntoElement {
    canvas(
        // The text before the canvas has its layout of this frame here, thus the editor can
        // scroll the caret onto the screen after the list.
        move |_, window, _| {
            let top = caret_top(&layout, offset, upstream);
            let width = CARET_WIDTH.to_pixels(window.rem_size());
            let place = Bounds::new(top, size(width, layout.line_height()));
            caret_place.set(Some(place));
            place
        },
        move |bounds, place, window, cx| {
            window.paint_quad(fill(place, color));
            // GPUI does not paint the list into a scroll layer while the list holds the text
            // input of the focus. In a layer, GPUI draws each row on the screen again at each
            // key. The editor registers the same input after the list, and macOS uses the last
            // one, thus this one changes only the layer.
            if let Some(editor) = editor.upgrade() {
                let input = ElementInputHandler::new(bounds, editor);
                window.handle_input(&focus, input, cx);
            }
        },
    )
    .absolute()
    .size_0()
}
