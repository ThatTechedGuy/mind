//! What: This file is responsible for the speed of the scroll of a drag near the edge of an area.
//! Why: a drag can drop at a place that is not on the screen. The page of a note and the page tree
//! of the sidebar scroll in the same way, thus the speed has one place.
//! How: one function gives the distance to scroll in this frame. The view scrolls its own list by
//! it and asks for the next frame, thus the list goes on scrolling while the pointer stays.

use gpui_kit::{Bounds, Pixels, Window};

use crate::theme::{DRAG_SCROLL_EDGE, DRAG_SCROLL_STEP};

/// The distance that a drag with the pointer at `y` scrolls the area `view` in this frame: more
/// than 0 to go down, and less than 0 to go up. It is faster nearer the edge. `None` when the
/// pointer is not near the top or bottom edge.
pub(super) fn drag_scroll_step(y: Pixels, view: Bounds<Pixels>, window: &Window) -> Option<Pixels> {
    let rem = window.rem_size();
    // In a short area, the middle third does not scroll.
    let edge = DRAG_SCROLL_EDGE.to_pixels(rem).min(view.size.height / 3.);
    let step = DRAG_SCROLL_STEP.to_pixels(rem);
    if y < view.top() + edge {
        Some(-step * ((view.top() + edge - y) / edge).min(1.))
    } else if y > view.bottom() - edge {
        Some(step * ((y - (view.bottom() - edge)) / edge).min(1.))
    } else {
        None
    }
}
