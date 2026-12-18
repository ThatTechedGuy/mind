//! What: This file is responsible for the heights of the items of the list of the editor. It
//! gives the list its estimated heights again, and it scrolls a new block onto the screen.
//! Why: the list forgets its estimated heights when its width or the zoom changes, and then the
//! scrollbar shows only the measured blocks. A new block has no height before the list lays it
//! out, thus a scroll to it before the layout can stop short of it.
//! How: two functions that run in a canvas after the list laid out each frame. They read and
//! change the `ListState`, and ask for one more frame when the change shows only then.

use super::*;

impl EditorView {
    /// Gives the estimated heights back to the list when its width or the zoom changed since
    /// the last time. It runs in each frame, after the list laid out its items.
    pub(super) fn keep_estimates(
        list: &ListState,
        estimates_for: &Cell<Option<(Pixels, Pixels)>>,
        window: &mut Window,
    ) {
        let now = (list.viewport_bounds().size.width, window.rem_size());
        if estimates_for.replace(Some(now)) == Some(now) {
            return;
        }
        // At a new width, the list forgot all its heights, thus nothing more is lost. At a new
        // zoom, all its heights are wrong. The reset also moves the list to the top, thus the
        // view puts it back.
        let top = list.logical_scroll_top();
        list.reset_with_uniform_height(list.item_count(), block_height_estimate(now.1));
        list.scroll_to(top);
        // After a reset, the list ignores the scroll wheel until it lays out again, and an
        // idle window does not lay out. This frame is already drawing, thus a refresh now does
        // nothing: the view asks for one more frame.
        window.on_next_frame(|window, _| window.refresh());
    }

    /// Scrolls the item in `reveal` onto the screen when it is not all on the screen. It runs
    /// after the list laid out this frame, thus a new block has its height. Before the layout,
    /// it has none, and a new block below the screen stayed below it. GPUI also moves an item
    /// that is already on the screen to the bottom edge, thus the view checks first.
    pub(super) fn reveal_measured(
        list: &ListState,
        reveal: &Cell<Option<usize>>,
        window: &mut Window,
    ) {
        let Some(item) = reveal.take() else {
            return;
        };
        let view = list.viewport_bounds();
        let shown = list
            .bounds_for_item(item)
            .is_some_and(|bounds| bounds.top() >= view.top() && bounds.bottom() <= view.bottom());
        if !shown {
            list.scroll_to_reveal_item(item);
            // This frame is already drawing, thus the next frame shows the new place.
            window.on_next_frame(|window, _| window.refresh());
        }
    }
}
