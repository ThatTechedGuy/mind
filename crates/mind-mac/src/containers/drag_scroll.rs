//! What: This file is responsible for the speed of the scroll of a drag near the edge of an area.
//! Why: a drag can drop at a place that is not on the screen. The page of a note and the page tree
//! of the sidebar scroll in the same way, and the columns of a board to the side, thus the speed has one place.
//! How: one function gives the distance to scroll in this frame. The view scrolls its own list by
//! it and asks for the next frame, thus the list goes on scrolling while the pointer stays.

use gpui_kit::{Pixels, Window};

use crate::theme::{DRAG_SCROLL_EDGE, DRAG_SCROLL_STEP};

/// The distance that a drag with the pointer at `at` scrolls an area from `start` to `end` in this
/// frame, along one axis: more than 0 to go to the end, and less than 0 to go to the start. It is
/// faster nearer the edge. `None` when the pointer is not near one of the two edges.
pub(super) fn drag_scroll_step(
    at: Pixels,
    (start, end): (Pixels, Pixels),
    window: &Window,
) -> Option<Pixels> {
    let rem = window.rem_size();
    // In a short area, the middle third does not scroll.
    let edge = DRAG_SCROLL_EDGE.to_pixels(rem).min((end - start) / 3.);
    let step = DRAG_SCROLL_STEP.to_pixels(rem);
    if at < start + edge {
        Some(-step * ((start + edge - at) / edge).min(1.))
    } else if at > end - edge {
        Some(step * ((at - (end - edge)) / edge).min(1.))
    } else {
        None
    }
}
