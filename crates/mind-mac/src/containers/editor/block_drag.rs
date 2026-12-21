//! What: This file is responsible for the drag of a block by its drag handle. The drag moves the
//! block with its children to a new place and a new depth. When the block is one of the selected
//! blocks, the drag moves all the selected blocks.
//! Why: as in Notion, the user moves a block with the mouse. Up and down choose the place, and
//! left and right choose the depth, thus one drag can also nest a block or move it back.
//! How: the handle starts a GPUI drag that carries a `DraggedBlock`. The editor follows it with
//! `on_drag_move`. The place is the gap above the middle of the nearest block under the
//! pointer. The depth is the depth of the block, one level more for each indent that the
//! pointer went to the right, and clamped to `outline::drop_depths`, thus the drop line never
//! shows an illegal depth. The rules do not look at the kind, thus each kind moves the same way.
//! Near the top or the bottom of the page, each frame scrolls the page a little, also in a
//! drag in the page margin. At the mouse
//! up, `outline::move_to` gives one `Op::MoveBlocks`, which is one undo group. A mouse up
//! outside the editor cancels the drag. A change re-renders only when the place or the depth
//! changes.

use std::ops::Range;

use gpui_kit::{Div, DragMoveEvent, EntityId, MouseUpEvent, Stateful};
use mind_editor::outline;

use super::{items::space_below, *};
use crate::components::drop_line::drop_line;
use crate::theme::{BLOCK_DROP_LINE, BLOCK_INDENT, DRAG_SCROLL_EDGE, DRAG_SCROLL_STEP};

/// The value that a drag of a block handle carries: the view and the block. Two views of one
/// note get the same drag, thus each view follows only its own.
#[derive(Debug, Clone, Copy)]
pub(super) struct DraggedBlock {
    /// The view of the handle.
    pub view: EntityId,
    /// The block of the handle.
    pub block: BlockId,
}

/// A drag of a block, while it goes on.
pub(super) struct BlockDrag {
    /// The block that moves, with its children.
    block: BlockId,
    /// The indexes of the blocks that move: the block and its children, or the selected
    /// blocks.
    range: Range<usize>,
    /// The x of the pointer when the drag started.
    start_x: Pixels,
    /// The pointer now.
    pointer: Point<Pixels>,
    /// The gap of the drop: the place before block `at`, or the end of the page.
    at: usize,
    /// The depth of the block after the drop.
    depth: u8,
}

impl BlockDrag {
    /// True when block `block` moves with the drag: the block of the drag or one of its
    /// children.
    pub fn moves(&self, block: usize) -> bool {
        self.range.contains(&block)
    }
}

impl EditorView {
    /// Adds the listeners of a drag of a block handle to the editor element. A mouse up in
    /// the editor drops the block, and a mouse up outside it cancels the drag. A mouse up also
    /// ends a drag in the page margin.
    pub(super) fn follow_block_drag(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_drag_move(cx.listener(Self::drag_block))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.end_margin_drag();
                    this.drop_block(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.end_margin_drag();
                    this.cancel_block_drag(cx);
                }),
            )
    }

    /// Follows a drag of a block handle of this view to the pointer of `event`.
    pub(super) fn drag_block(
        &mut self,
        event: &DragMoveEvent<DraggedBlock>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dragged = *event.drag(cx);
        if dragged.view != cx.entity_id() {
            return;
        }
        let position = event.event.position;
        if self.block_drag.as_ref().map(|drag| drag.block) != Some(dragged.block) {
            self.block_menu = None;
            self.slash = None;
            let document = self.note.read(cx).document();
            let Some(index) = document.index_of(dragged.block) else {
                return;
            };
            let range = self.blocks_of(index, cx);
            self.block_drag = Some(BlockDrag {
                block: dragged.block,
                at: range.start,
                depth: document.blocks()[range.start].depth(),
                range,
                start_x: position.x,
                pointer: position,
            });
        }
        if let Some(drag) = &mut self.block_drag {
            drag.pointer = position;
        }
        self.aim_drag(window, cx);
    }

    /// Sets the place and the depth of the drop from the pointer. It re-renders only when they
    /// change.
    fn aim_drag(&mut self, window: &Window, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let Some(drag) = &self.block_drag else {
            return;
        };
        let Some(index) = document.index_of(drag.block) else {
            self.block_drag = None;
            cx.notify();
            return;
        };
        let range = self.blocks_of(index, cx);
        let at = self
            .gap_at(drag.pointer.y, document.blocks().len(), window)
            .unwrap_or(drag.at);
        let indent = BLOCK_INDENT.to_pixels(window.rem_size());
        let levels = ((drag.pointer.x - drag.start_x) / indent).round() as i16;
        let first = i16::from(document.blocks()[range.start].depth());
        // With no legal depth at this gap, the drop line stays at the last legal gap. The
        // blocks at their own place always have a legal depth.
        let Some(legal) = outline::drop_depths(document, range.clone(), at) else {
            return;
        };
        let depth = (first + levels).clamp(i16::from(*legal.start()), i16::from(*legal.end()));
        let depth = depth as u8;
        let Some(drag) = &mut self.block_drag else {
            return;
        };
        if (drag.at, drag.depth, &drag.range) != (at, depth, &range) {
            (drag.at, drag.depth, drag.range) = (at, depth, range);
            cx.notify();
        }
    }

    /// The gap of the drop for a pointer at `y`: before the first row on the screen whose
    /// middle is below `y`, or after the last row on the screen. A gap is the index of the
    /// block after it, or `len`, the number of blocks, at the end of the page. `None` when the
    /// list has no row on the screen.
    fn gap_at(&self, y: Pixels, len: usize, window: &Window) -> Option<usize> {
        let shown = self.shown.borrow();
        let first = self.list.logical_scroll_top().item_ix.max(1);
        let bottom = self.list.viewport_bounds().bottom();
        let mut gap = None;
        for item in first..=shown.len() {
            let Some(bounds) = self.list.bounds_for_item(item) else {
                break;
            };
            let below = space_below(item, shown.len()).to_pixels(window.rem_size());
            let middle = bounds.top() + (bounds.size.height - below) / 2.;
            if y < middle {
                return shown.block(item);
            }
            // After a row, the gap is before the next row, past the hidden blocks.
            gap = Some(shown.block(item + 1).unwrap_or(len));
            if bounds.bottom() > bottom {
                break;
            }
        }
        gap
    }

    /// Moves the dragged blocks to the place and the depth of the drop, as one undo group. The
    /// caret stays at its place in the text, and the selected blocks stay selected.
    pub(super) fn drop_block(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.block_drag.take() else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let start = drag.range.start;
        let Some(op) = outline::move_to(document, drag.range.clone(), drag.at, drag.depth) else {
            return;
        };
        if let Some(selection) = self.block_selection
            && self.selected_range(cx) == Some(drag.range)
        {
            self.move_selected(op, selection, start, cx);
            return;
        }
        // The indexes of the selected blocks are wrong after the move.
        self.block_selection = None;
        let by = cx.entity_id();
        let block = self
            .note
            .update(cx, |note, cx| note.edit(op.clone(), by, cx));
        self.show_edit(&op, block, cx);
        let document = self.note.read(cx).document();
        self.selection = self.selection.map(|s| s.after(&op, block, document));
    }

    /// Ends the drag with no move, such as at a mouse up outside the editor.
    pub(super) fn cancel_block_drag(&mut self, cx: &mut Context<Self>) {
        if self.block_drag.take().is_some() {
            cx.notify();
        }
    }

    /// Scrolls the page a little when the pointer of a drag of a handle, of a row or the corner
    /// of a table, or of a drag in the margin is near its top or bottom edge, and asks for the
    /// next frame, thus the page goes on scrolling while the pointer stays.
    pub(super) fn drag_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let table_y = self.table_drag.as_ref().and_then(|drag| drag.scroll_y());
        let y = match (&self.block_drag, table_y, self.margin_drag) {
            (Some(drag), _, _) => drag.pointer.y,
            (None, Some(y), _) | (None, None, Some((_, y))) => y,
            (None, None, None) => return,
        };
        let view = self.list.viewport_bounds();
        let edge = DRAG_SCROLL_EDGE.to_pixels(window.rem_size());
        let step = DRAG_SCROLL_STEP.to_pixels(window.rem_size());
        // Faster nearer the edge.
        let delta = if y < view.top() + edge {
            -step * ((view.top() + edge - y) / edge).min(1.)
        } else if y > view.bottom() - edge {
            step * ((y - (view.bottom() - edge)) / edge).min(1.)
        } else {
            return;
        };
        if view.size.height <= edge * 2. {
            return;
        }
        self.list.scroll_by(delta);
        match (self.block_drag.is_some(), table_y.is_some()) {
            (true, _) => self.aim_drag(window, cx),
            (false, true) => self.aim_table_drag(window, cx),
            (false, false) => self.select_to_pointer(cx),
        }
        window.request_animation_frame();
    }

    /// The drop line of the drag: at the gap of the drop, from the start of the text at the
    /// depth of the drop to the end of the column. `None` when no drag goes on, or the gap is
    /// not on the screen. Its label is the depth of the drop.
    pub(super) fn drop_line(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let drag = self.block_drag.as_ref()?;
        let len = self.note.read(cx).document().blocks().len();
        let shown = self.shown.borrow();
        let rows = shown.len();
        let rem = window.rem_size();
        let y = match drag.at < len {
            true => self.list.bounds_for_item(shown.item(drag.at))?.top(),
            false => {
                self.list.bounds_for_item(rows)?.bottom() - space_below(rows, rows).to_pixels(rem)
            }
        };
        let item = self
            .list
            .bounds_for_item(shown.item(drag.at.min(len - 1)))?;
        let side = PAGE_MIN_SIDE_PADDING.to_pixels(rem);
        let inner = item.size.width - side * 2.;
        let column = inner.min(PAGE_TEXT_WIDTH.to_pixels(rem));
        let left = item.left() + side + (inner - column) / 2.;
        let padding = BLOCK_PADDING_X.to_pixels(rem);
        let start = left + padding + BLOCK_INDENT.to_pixels(rem) * f32::from(drag.depth);
        let end = left + column - padding;
        let thick = BLOCK_DROP_LINE.to_pixels(rem);
        // The editor is `relative`, and the list fills it, thus the list origin is its origin.
        let origin = self.list.viewport_bounds().origin;
        let bounds = Bounds::new(
            point(start - origin.x, y - origin.y - thick / 2.),
            size((end - start).max(px(0.)), thick),
        );
        let palette = Theme::global(cx).palette();
        Some(drop_line(
            "drop-line",
            bounds,
            drag.depth.to_string(),
            palette,
        ))
    }
}
