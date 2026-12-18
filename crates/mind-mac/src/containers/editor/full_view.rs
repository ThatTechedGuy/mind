//! What: This file is responsible for the full view of an HTML artifact. In the full view, the
//! artifact fills all of the window below the tabs, and it covers the sidebar. The button in the
//! bar of the artifact and Esc close the full view.
//! Why: a page or a long code is hard to use in a row of the text column. The full view is a state
//! of this view, not of the block, thus it has no undo and no save, and the other views of the note
//! do not change.
//! How: `Artifacts::full` holds the id of the block. The item of the block in the list is then
//! empty, and `full_view` draws the same row view in a box over the window. The box is `deferred`,
//! thus it draws over the sidebar, and the menus of the editor draw over it. The row gives the same
//! web view the frame of the box, thus the page does not load again. The other web views do not
//! paint while the full view shows, because a native view would draw over the box. The editor adds
//! `FULL_VIEW_CONTEXT` to its keys, where Esc sends `CloseFullView`. The list keeps no height for
//! the empty item, thus the view keeps the scroll place of the list and gives it back at the end.
//! When the focus leaves the editor, such as for the settings or the search window, the full view
//! closes, because they would draw under it.

use gpui_kit::{Div, Stateful, anchored, deferred};

use super::*;
use crate::{
    app::commands::CloseFullView,
    theme::{SPACE, TAB_BAR_HEIGHT},
};

/// The row of artifact `block` in the full view. It fills the box of the full view, and has no
/// indent and no block handle. The code scrolls in it when it is longer than the window.
pub(super) fn full_row(block: usize) -> Stateful<Div> {
    div()
        .id(("block", block as u64))
        .size_full()
        .flex()
        .overflow_y_scroll()
        .py(BLOCK_PADDING_Y)
        .px(BLOCK_PADDING_X)
}

impl EditorView {
    /// True when block `block` is the artifact that fills the window.
    pub(super) fn is_full(&self, block: usize, cx: &App) -> bool {
        let id = self.note.read(cx).document().blocks()[block].id();
        self.artifacts.full == Some(id)
    }

    /// Shows artifact `block` in all of the window, or closes the full view when it shows it.
    /// The editor gets the focus, thus Esc closes the full view.
    pub(super) fn toggle_full_view(
        &mut self,
        block: BlockId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let full = (self.artifacts.full != Some(block)).then_some(block);
        self.set_full_view(full, cx);
        window.focus(&self.focus, cx);
    }

    /// Closes the full view. False when no artifact fills the window.
    fn close_full_view(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.artifacts.full.is_some();
        if open {
            self.set_full_view(None, cx);
        }
        open
    }

    /// Shows artifact `full` in all of the window, or no artifact. The list measures the items
    /// of the old and the new artifact again, because an item in the full view is empty. An
    /// empty item can make the list scroll back, thus the list gets its scroll place of before
    /// the full view again when the full view closes.
    fn set_full_view(&mut self, full: Option<BlockId>, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.artifacts.full, full);
        match (old, full) {
            (None, Some(_)) => self.artifacts.scroll = Some(self.list.logical_scroll_top()),
            (Some(_), None) => {
                if let Some(scroll) = self.artifacts.scroll.take() {
                    self.list.scroll_to(scroll);
                }
            }
            (None, None) | (Some(_), Some(_)) => {}
        }
        let document = self.note.read(cx).document();
        let shown = self.shown.borrow();
        for id in [old, full].into_iter().flatten() {
            if let Some(index) = document.index_of(id) {
                let item = shown.item(index);
                self.list.remeasure_items(item..item + 1);
            }
        }
        cx.notify();
    }

    /// A listener that closes the full view when the focus leaves the editor in an active
    /// window. A switch to another app keeps the full view.
    pub(super) fn close_full_view_on_focus_out(
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.on_focus_out(focus, window, |this, _, window, cx| {
            if window.is_window_active() {
                this.close_full_view(cx);
            }
        })
    }

    /// Adds the listener of `CloseFullView`, which Esc sends in the full view.
    pub(super) fn listen_full_view(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element.on_action(cx.listener(|this, _: &CloseFullView, _, cx| {
            this.close_full_view(cx);
        }))
    }

    /// The box of the full view over the window below the tabs, with the row of the artifact,
    /// or `None` when no artifact fills the window. A block that an op removed shows nothing.
    pub(super) fn full_view(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let block = self
            .note
            .read(cx)
            .document()
            .index_of(self.artifacts.full?)?;
        let row = self.row_view(block, window, cx);
        let top = TAB_BAR_HEIGHT.to_pixels(window.rem_size());
        let size = window.viewport_size();
        let palette = Theme::global(cx).palette();
        let view = div()
            .id("artifact-full-view")
            .w(size.width)
            .h(size.height - top)
            .p(SPACE)
            .bg(palette.bg_base)
            // The list and the sidebar under the box do not get the pointer.
            .occlude()
            .child(row)
            .test_support();
        // The menus of the editor have a higher priority, thus they draw over the box.
        Some(deferred(
            anchored().position(point(Pixels::ZERO, top)).child(view),
        ))
    }
}
