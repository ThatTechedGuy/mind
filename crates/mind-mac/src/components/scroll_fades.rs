//! What: This file is responsible for the fades at the top and at the bottom of an area that
//! scrolls.
//! Why: all the lists and pages of the app must show their edges the same way. Content that
//! goes under an edge fades out, thus the user sees that there is more of it.
//! How: an element that goes over the area, after the content. At each frame, it reads the
//! scroll position from the handle of the area, with no new render. A fade shows only at an
//! edge with more content past it. Thus at the start and at the end, nothing covers the first
//! or the last item. Each area also has space after its last item, thus the item does not
//! touch the edge.

use crate::theme::FADE_HEIGHT;
use gpui_kit::{
    AnyElement, AvailableSpace, Pixels, Rgba, TestSupportExt as _, canvas,
    component::scroll::ScrollbarHandle, div, linear_color_stop, linear_gradient, point, prelude::*,
    px, size,
};

/// A scroll position nearer than this to an edge is at the edge. Thus a part of a pixel that
/// stays after a scroll does not show a fade.
const AT_EDGE: Pixels = px(0.5);

/// The fades of the area that `scroll` tracks, in `colour`: the background of the area. Put it
/// in the same `relative` box as the area, after the area and before its scrollbar. It fills
/// the box. A caller can change its position, such as to go into the padding of the box.
pub fn scroll_fades<H: ScrollbarHandle + Clone>(
    scroll: &H,
    colour: Rgba,
) -> impl IntoElement + Styled {
    // `clone` gives a second handle to the same scroll position, not a copy of the content.
    let scroll = scroll.clone();
    canvas(
        // The canvas lays out after the area, which is before it in the tree. Thus the handle
        // has the scroll position of this frame, also while the user scrolls.
        move |bounds, window, cx| {
            let scrolled = -scroll.offset().y;
            let fade_height = FADE_HEIGHT.to_pixels(window.rem_size());
            let end = scroll.content_size().height - scroll.viewport_bounds().size.height;
            let mut fades = Vec::new();
            if scrolled > AT_EDGE {
                fades.push((fade("scroll-fade-top", 180., colour), bounds.origin));
            }
            if scrolled < end - AT_EDGE {
                let origin = point(bounds.left(), bounds.bottom() - fade_height);
                fades.push((fade("scroll-fade-bottom", 0., colour), origin));
            }
            let space = size(bounds.size.width, fade_height).map(AvailableSpace::Definite);
            for (fade, origin) in &mut fades {
                fade.prepaint_as_root(*origin, space, window, cx);
            }
            fades
        },
        |_, fades, window, cx| {
            for (mut fade, _) in fades {
                fade.paint(window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// One fade. It has `colour` at the edge and is clear at the content. `angle` is
/// 0 for the bottom edge and 180 for the top edge. GPUI cannot blur what is behind an
/// element, thus a fade is the nearest effect.
fn fade(id: &'static str, angle: f32, colour: Rgba) -> AnyElement {
    div()
        .id(id)
        .size_full()
        .bg(linear_gradient(
            angle,
            linear_color_stop(colour, 0.),
            linear_color_stop(colour.alpha(0.), 1.),
        ))
        // Lets the tests find a fade. In the app, it does nothing.
        .test_support()
        .into_any_element()
}
