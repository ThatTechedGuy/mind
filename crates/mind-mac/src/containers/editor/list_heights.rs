//! What: This file is responsible for the heights of the items of the list of the editor. It
//! gives the list its estimated heights again, and it scrolls a new block onto the screen. In a
//! block higher than the screen, it scrolls the caret onto the screen.
//! Why: the list forgets its estimated heights when its width or the zoom changes, and then the
//! scrollbar shows only the measured blocks. A new block has no height before the list lays it
//! out, thus a scroll to it before the layout can stop short of it.
//! How: two functions that run in a canvas after the list laid out each frame. They read and
//! change the `ListState`, and ask for one more frame when the change shows only then.

use super::*;

/// The height that the list gives a block before it measures it: one line of text with the
/// padding and the gap. With it, the scrollbar has a good size from the first frame. The list
/// puts the real height in its place when the block comes on the screen. `rem_size` gives the
/// zoom.
pub(super) fn block_height_estimate(rem_size: Pixels) -> Pixels {
    (LINE_BODY + BLOCK_PADDING_Y * 2. + BLOCK_GAP).to_pixels(rem_size)
}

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
    /// that is already on the screen to the bottom edge, thus the view checks first. An item
    /// higher than the screen cannot be all on it: then `caret`, the place of the caret in this
    /// frame, comes onto the screen.
    pub(super) fn reveal_measured(
        list: &ListState,
        reveal: &Cell<Option<usize>>,
        caret: Option<Bounds<Pixels>>,
        window: &mut Window,
    ) {
        let Some(item) = reveal.take() else {
            return;
        };
        let view = list.viewport_bounds();
        let bounds = list.bounds_for_item(item);
        let tall = bounds.is_some_and(|bounds| bounds.size.height > view.size.height);
        // The distance to scroll down, or up when it is below zero.
        let delta = match caret {
            Some(caret) if tall => {
                (caret.top() - view.top()).min(Pixels::ZERO)
                    + (caret.bottom() - view.bottom()).max(Pixels::ZERO)
            }
            _ if bounds.is_some_and(|b| b.top() >= view.top() && b.bottom() <= view.bottom()) => {
                Pixels::ZERO
            }
            _ => {
                list.scroll_to_reveal_item(item);
                window.on_next_frame(|window, _| window.refresh());
                return;
            }
        };
        if delta != Pixels::ZERO {
            list.scroll_by(delta);
            // This frame is already drawing, thus the next frame shows the new place.
            window.on_next_frame(|window, _| window.refresh());
        }
    }
}
