//! What: This file is responsible for the drag of a row of the sidebar. The drag of a row under
//! "Private" moves the page, with all the pages inside it, above, below, or into another page. The
//! drag of a favourite changes the order of the favourites.
//! Why: as in Notion, the user puts the pages in order and nests them with the mouse.
//! How: a row starts a GPUI drag that carries a `DraggedPage`. The box around the list follows it
//! with `on_drag_move`. All the rows have one height, thus the row under the pointer comes from
//! arithmetic, with no search. `DropSpot::at` and `FavouriteRows::gap_at` in `mind-core` give the
//! spot, and only a new spot asks the tree whether the row can go there. A line shows a drop between
//! two rows, at the depth of the page after the drop. A fill on a row shows a drop into its page. At
//! the mouse up, the library moves the page, and opens the page that it went into.
//!
//! A row drops only in its own section. A favourite is a second way to a page and not its place,
//! thus a drag to the other section would have no clear result. There, and out of the box, no drop
//! shows and a mouse up changes nothing. The "Private" header is a part of both sections: it is the
//! end of the favourites and the top of the tree. The area past the last row, down to the settings
//! row, drops at the end of the top level. Near the top or bottom edge of the list, each frame
//! scrolls the list a little.

use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, DragMoveEvent, MouseButton, MouseUpEvent, Pixels,
    Window, point, prelude::*, size,
};
use mind_core::{DropSpot, PageId};

use super::{Section, Sidebar, items::Items};
use crate::{
    components::{
        drop_line::{drop_fill, drop_line},
        sidebar_parts::{DraggedPage, tree_indent},
    },
    containers::drag_scroll::drag_scroll_step,
    services::library::Library,
    theme::{BLOCK_DROP_LINE, Theme},
};

/// A drag of a row, while it goes on.
pub(super) struct PageDrag {
    /// The page of the row that moves.
    pub(super) page: PageId,
    /// The section of the row. A favourite is in its own section.
    pub(super) section: Section,
    /// The y of the pointer, or `None` while the pointer is out of the area of the drag.
    pointer: Option<Pixels>,
    /// The spot under the pointer.
    aim: Option<Aim>,
}

/// The spot under the pointer of a drag.
struct Aim {
    /// The index in the list of the row of the spot, or of the row below the gap of a favourite. It
    /// is the number of items for the end of the list.
    item: usize,
    spot: Spot,
    /// Whether a drop here moves the row. If not, nothing shows.
    moves: bool,
}

/// The place of a drop.
#[derive(Clone, Copy, PartialEq)]
enum Spot {
    /// A place in the tree.
    Tree(DropSpot),
    /// A gap between two favourites.
    Favourites(usize),
}

impl Spot {
    /// The spot for a drag of a row of `section` at `y` from the top of the list, in heights of a
    /// row, with the index of its item. `None` in the other section.
    fn at(y: f32, section: Section, library: &Library) -> Option<(usize, Self)> {
        let items = Items::new(library);
        let (header, first) = (items.private_header(), items.first_private());
        match section {
            Section::Favourite(_) if y < first as f32 => {
                let rows = library.favourite_rows();
                let gap = rows.gap_at(y - Items::FIRST_FAVOURITE as f32);
                let item = Items::FIRST_FAVOURITE + rows.gap_row(gap);
                Some((item, Self::Favourites(gap)))
            }
            Section::Private if y >= header as f32 => {
                // On the header, the first row counts.
                let y = (y - first as f32).max(0.);
                let item = (first + y as usize).min(items.count());
                Some((item, Self::Tree(DropSpot::at(library.rows(), y))))
            }
            Section::Favourite(_) | Section::Private => None,
        }
    }
}

impl Sidebar {
    /// Adds the listeners of a drag of a row to `area`, the box around the list. A mouse up in it
    /// drops the row, and a mouse up out of it cancels the drag.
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
        let section = match dragged.favourite {
            true => Section::Favourite(dragged.page),
            false => Section::Private,
        };
        match &mut self.drag {
            Some(drag) if (drag.page, drag.section) == (dragged.page, section) => {
                drag.pointer = pointer;
            }
            _ => {
                self.drag = Some(PageDrag {
                    page: dragged.page,
                    section,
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
        let aim = drag
            .pointer
            .zip(list.bounds_for_item(0))
            .and_then(|(y, first)| {
                // On the settings row, the nearest row that shows counts.
                let y = y.clamp(list.bounds().top(), list.bounds().bottom());
                let y = (y - first.top() - list.offset().y) / first.size.height;
                Spot::at(y, drag.section, library)
            });
        if aim == drag.aim.as_ref().map(|aim| (aim.item, aim.spot)) {
            return;
        }
        drag.aim = aim.map(|(item, spot)| Aim {
            item,
            spot,
            moves: match spot {
                Spot::Tree(spot) => library.can_drop(drag.page, spot),
                Spot::Favourites(gap) => library.can_drop_favourite(drag.page, gap),
            },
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
        let bounds = list.bounds();
        if let Some(step) = drag
            .pointer
            .and_then(|y| drag_scroll_step(y, (bounds.top(), bounds.bottom()), window))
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

    /// Moves the row of the drag to the spot under the pointer.
    fn drop_page(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        cx.notify();
        if let Some(aim) = drag.aim {
            self.library.update(cx, |library, cx| match aim.spot {
                Spot::Tree(spot) => library.move_page(drag.page, spot, cx),
                Spot::Favourites(gap) => library.move_favourite(drag.page, gap, cx),
            });
        }
    }

    /// The line or the fill at the spot of the drag, in the coordinates of the box of the list.
    /// `None` when no drag goes on, or when a drop does not move the row. The label of the line is
    /// the depth of the row after the drop.
    pub(super) fn drop_view(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let aim = self.drag.as_ref()?.aim.as_ref().filter(|aim| aim.moves)?;
        let palette = Theme::global(cx).palette();
        let list = self.scroll.0.borrow().base_handle.clone();
        let (view, first) = (list.bounds(), list.bounds_for_item(0)?);
        let (width, height) = (first.size.width, first.size.height);
        let left = first.left() - view.left();
        let top_of = |item: usize| first.top() - view.top() + list.offset().y + height * item;
        let depth = match aim.spot {
            Spot::Tree(spot) => spot.line_depth(),
            Spot::Favourites(_) => Some(0),
        };
        let Some(depth) = depth else {
            let bounds = Bounds::new(point(left, top_of(aim.item)), size(width, height));
            return Some(drop_fill("page-drop-fill", bounds, palette));
        };
        let rem = window.rem_size();
        let (indent, thick) = (
            tree_indent(depth).to_pixels(rem),
            BLOCK_DROP_LINE.to_pixels(rem),
        );
        let gap = match aim.spot {
            Spot::Tree(DropSpot::Below(_)) => aim.item + 1,
            Spot::Tree(DropSpot::Above(_) | DropSpot::Inside(_) | DropSpot::End)
            | Spot::Favourites(_) => aim.item,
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
