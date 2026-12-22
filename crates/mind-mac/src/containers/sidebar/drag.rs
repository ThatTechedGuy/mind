//! What: This file is responsible for the drag of a page in the tree of the sidebar. The drag moves
//! the page, with all the pages inside it, above, below, or into another page.
//! Why: as in Notion, the user puts the pages in order and nests them with the mouse.
//! How: a row starts a GPUI drag that carries a `DraggedPage`. The box around the tree follows it
//! with `on_drag_move`. All the rows have one height, thus the row under the pointer comes from
//! arithmetic, with no search. `DropSpot::at` in `mind-core` gives the spot, and only a new spot
//! asks the tree whether the page can go there. A line shows a drop between two rows, at the depth
//! of the page after the drop. A fill on a row shows a drop into its page. At the mouse up, the
//! library moves the page, and opens the page that it went into.
//!
//! The area of the drag goes from the "Private" header to the settings row. The area past the last
//! row drops at the end of the top level. Out of the area, no drop shows, and a mouse up cancels
//! the drag. Near the top or bottom edge of the list, each frame scrolls the list a little.

use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, DragMoveEvent, MouseButton, MouseUpEvent, Pixels,
    Window, point, prelude::*, size,
};
use mind_core::{DropSpot, PageId};

use super::Sidebar;
use crate::{
    components::{
        drop_line::{drop_fill, drop_line},
        sidebar_parts::{DraggedPage, tree_indent},
    },
    containers::drag_scroll::drag_scroll_step,
    theme::{BLOCK_DROP_LINE, Theme},
};

/// A drag of a page, while it goes on.
pub(super) struct PageDrag {
    /// The page that moves.
    pub(super) page: PageId,
    /// The y of the pointer, or `None` while the pointer is out of the area of the drag.
    pointer: Option<Pixels>,
    /// The spot under the pointer.
    aim: Option<Aim>,
}

/// The spot under the pointer of a drag.
struct Aim {
    /// The index of the row of the spot, or the number of rows for the end of the tree.
    row: usize,
    spot: DropSpot,
    /// Whether a drop here moves the page. If not, nothing shows.
    moves: bool,
}

impl Sidebar {
    /// Adds the listeners of a drag of a page to `area`, the box around the tree. A mouse up in it
    /// drops the page, and a mouse up out of it cancels the drag.
    pub(super) fn follow_page_drag(area: Div, cx: &mut Context<Self>) -> Div {
        area.on_drag_move(cx.listener(Self::drag_page))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|sidebar, _: &MouseUpEvent, _, cx| sidebar.drop_page(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|sidebar, _: &MouseUpEvent, _, cx| {
                    if sidebar.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
    }

    /// Follows a drag of a row of this sidebar to the pointer of `event`.
    fn drag_page(
        &mut self,
        event: &DragMoveEvent<DraggedPage>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dragged = *event.drag(cx);
        // Two windows show the same tree, thus each sidebar follows only its own drag.
        if dragged.view != cx.entity_id() {
            return;
        }
        let position = event.event.position;
        let pointer = event.bounds.contains(&position).then_some(position.y);
        match &mut self.drag {
            Some(drag) if drag.page == dragged.page => drag.pointer = pointer,
            _ => {
                self.drag = Some(PageDrag {
                    page: dragged.page,
                    pointer,
                    aim: None,
                });
                cx.notify();
            }
        }
        self.aim_page_drag(cx);
    }

    /// Finds the spot under the pointer. It asks the tree and draws again only when the spot
    /// changes.
    fn aim_page_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let list = self.scroll.0.borrow().base_handle.clone();
        let library = self.library.read(cx);
        let rows = library.rows();
        let aim = drag
            .pointer
            .zip(list.bounds_for_item(0))
            .map(|(y, first)| {
                // On the header and on the settings row, the nearest row that shows counts.
                let y = y.clamp(list.bounds().top(), list.bounds().bottom());
                let y = (y - first.top() - list.offset().y) / first.size.height;
                (y.max(0.) as usize, DropSpot::at(rows, y))
            })
            .map(|(row, spot)| (row.min(rows.len()), spot));
        if aim == drag.aim.as_ref().map(|aim| (aim.row, aim.spot)) {
            return;
        }
        drag.aim = aim.map(|(row, spot)| Aim {
            row,
            spot,
            moves: library.can_drop(drag.page, spot),
        });
        cx.notify();
    }

    /// Scrolls the list a little when the pointer of a drag is near its top or bottom edge, and
    /// asks for the next frame. Each frame of a drag calls it, thus the spot is also correct after
    /// a turn of the wheel or a change of the rows.
    pub(super) fn scroll_page_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        let list = self.scroll.0.borrow().base_handle.clone();
        if let Some(step) = drag
            .pointer
            .and_then(|y| drag_scroll_step(y, list.bounds(), window))
        {
            let now = list.offset();
            let y = (now.y - step).clamp(-list.max_offset().y, Pixels::ZERO);
            // At the end of the list, no more frames are necessary.
            if y != now.y {
                list.set_offset(point(now.x, y));
                window.request_animation_frame();
            }
        }
        self.aim_page_drag(cx);
    }

    /// Moves the page of the drag to the spot under the pointer.
    fn drop_page(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.notify();
        if let Some(aim) = drag.aim {
            self.library
                .update(cx, |library, cx| library.move_page(drag.page, aim.spot, cx));
        }
    }

    /// The line or the fill at the spot of the drag, in the coordinates of the box of the list.
    /// `None` when no drag goes on, or when a drop does not move the page. The label of the line is
    /// the depth of the page after the drop.
    pub(super) fn drop_view(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let aim = self.drag.as_ref()?.aim.as_ref().filter(|aim| aim.moves)?;
        let palette = Theme::global(cx).palette();
        let list = self.scroll.0.borrow().base_handle.clone();
        let (view, first) = (list.bounds(), list.bounds_for_item(0)?);
        let (width, height) = (first.size.width, first.size.height);
        let left = first.left() - view.left();
        let top_of = |row: usize| first.top() - view.top() + list.offset().y + height * row;
        let Some(depth) = aim.spot.line_depth() else {
            let bounds = Bounds::new(point(left, top_of(aim.row)), size(width, height));
            return Some(drop_fill("page-drop-fill", bounds, palette));
        };
        let rem = window.rem_size();
        let (indent, thick) = (
            tree_indent(depth).to_pixels(rem),
            BLOCK_DROP_LINE.to_pixels(rem),
        );
        let gap = match aim.spot {
            DropSpot::Below(_) => aim.row + 1,
            DropSpot::Above(_) | DropSpot::Inside(_) | DropSpot::End => aim.row,
        };
        // The edge of a row that is cut by the edge of the list can be a little out of the list.
        let y = (top_of(gap) - thick / 2.).clamp(Pixels::ZERO, view.size.height - thick);
        let bounds = Bounds::new(point(left + indent, y), size(width - indent, thick));
        Some(drop_line(
            "page-drop-line",
            bounds,
            depth.to_string(),
            palette,
        ))
    }
}
