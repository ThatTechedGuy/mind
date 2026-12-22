//! What: This file is responsible for the path of the notes on the screen: the note of the active tab
//! and the note of the side peek. It also gives the bars the room for the path.
//! Why: a rename, a move, Undo, and the Trash can each change the path, also from another window.
//! The bars draw in many frames, and the path changes in few of them.
//! How: methods of `TabsView`. The library tells the view about each change of the tree, and the
//! view then reads the paths again. It also reads them when another note shows. A frame only draws
//! the path that the tab keeps. A hidden tab gets its path when it shows, thus many tabs cost
//! nothing.

use std::iter;

use gpui_kit::Pixels;

use super::*;
use crate::theme::SIDE_PEEK_MIN_WIDTH;

impl TabsView {
    /// Reads the paths of the notes on the screen again, and draws again when one changed.
    pub(super) fn refresh_paths(&mut self, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        let mut changed = false;
        for tab in iter::once(&mut self.tabs[self.active]).chain(&mut self.peek) {
            let Some(page) = &tab.page else {
                continue;
            };
            let mut path = library.path(page.id());
            // Before the tree loads, the path is only the note.
            if path.is_empty() {
                path.push(page);
            }
            if !path.iter().copied().eq(tab.path.iter()) {
                tab.path = path.into_iter().cloned().collect();
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Opens the note `id` of a path with `open`: in the active tab or in the side peek. A note
    /// that went to the Trash while a menu showed it does not open.
    pub(super) fn on_open_in_path(
        open: fn(&mut Self, Page, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> OnPick<PageId> {
        // A weak handle does not keep this view alive.
        let view = cx.entity().downgrade();
        Rc::new(move |id, window, cx| {
            let _ = view.update(cx, |this, cx| {
                if let Some(page) = this.library.read(cx).page(id).cloned() {
                    open(this, page, window, cx);
                }
            });
        })
    }

    /// The widths of the bar of the note and of the bar of the side peek, as far as the window
    /// shows them. They come from the window, as the width of the tabs, thus no frame measures.
    pub(super) fn bar_widths(&self, window: &Window, cx: &App) -> (Pixels, Pixels) {
        let theme = Theme::global(cx);
        let area = window.viewport_size().width - theme.to_px(self.left);
        let peek = match self.peek {
            Some(_) => (area * self.peek_share)
                .max(theme.to_px(SIDE_PEEK_MIN_WIDTH))
                .min(area),
            None => px(0.),
        };
        (area - peek, peek)
    }
}
