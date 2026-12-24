//! What: This file is responsible for the marks on the blocks that an assistant changed. A mark shows
//! until the user looks at the block.
//! Why: the user must find the change in a long note. A mark that never goes away would tell nothing.
//! How: the library has the marks. While the note has marks, a timer runs. A marked block that is on the
//! screen at two ticks in a row, in the active window, is seen. A tick asks for a new frame, thus the
//! next tick knows whether the note still draws: the note of a tab in the background does not. A row of
//! a table shows the marks of its cells.

use std::{collections::HashSet, time::Duration};

use super::*;

/// The time between two ticks.
const LOOK_TIME: Duration = Duration::from_secs(2);

/// What the view knows of the look of the user.
#[derive(Default)]
pub(super) struct Looks {
    /// Whether the view drew since the last tick.
    drawn: bool,
    /// The ticks, while the note has marks.
    ticks: Option<gpui_kit::Task<()>>,
}

impl EditorView {
    /// The marks of block `block`, and of its cells when it is a row of a table.
    fn marks_of<'a>(
        &self,
        block: usize,
        cx: &'a App,
    ) -> impl Iterator<Item = (BlockId, &'a String)> + use<'a> {
        // An old version of the note has the blocks of now, but the marks are not a part of it.
        let marks = self
            .backlinks
            .as_ref()
            .and_then(|_| self.library.read(cx).marks(self.page));
        let document = self.note.read(cx).document();
        marks.into_iter().flat_map(move |marks| {
            let end = match document.blocks()[block].kind() == BlockKind::TableRow {
                true => document.children_end(block),
                false => block + 1,
            };
            let blocks = document.blocks()[block..end].iter();
            blocks.filter_map(|block| Some((block.id(), marks.get(&block.id())?)))
        })
    }

    /// The assistant that changed block `block`, until the user looks at the block.
    pub(super) fn changed_by(&self, block: usize, cx: &App) -> Option<SharedString> {
        let (_, author) = self.marks_of(block, cx).next()?;
        Some(author.clone().into())
    }

    /// Starts the ticks when the note has marks. The view calls it in each frame.
    pub(super) fn look_at_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.looks.drawn = true;
        if self.looks.ticks.is_some() || self.library.read(cx).marks(self.page).is_none() {
            return;
        }
        self.looks.ticks = Some(cx.spawn_in(window, async move |this, cx| {
            let mut before = HashSet::new();
            loop {
                cx.background_executor().timer(LOOK_TIME).await;
                let more = this.update_in(cx, |this, window, cx| {
                    before = this.tick(&before, window, cx);
                    this.looks.ticks.is_some()
                });
                // It fails only when the view or the window is gone.
                if !matches!(more, Ok(true)) {
                    return;
                }
            }
        }));
    }

    /// Removes the marks that are on the screen and in `before`, those of the last tick. Returns the marks
    /// on the screen.
    fn tick(
        &mut self,
        before: &HashSet<BlockId>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> HashSet<BlockId> {
        let now = match mem::take(&mut self.looks.drawn) && window.is_window_active() {
            true => self.marks_on_screen(cx),
            false => HashSet::new(),
        };
        let seen = before.intersection(&now).copied().collect();
        let page = self.page;
        let more = self.library.update(cx, |library, cx| {
            library.saw(page, seen, cx);
            library.marks(page).is_some()
        });
        if !more {
            self.looks.ticks = None;
        }
        cx.notify();
        now
    }

    /// The marked blocks on the screen.
    fn marks_on_screen(&self, cx: &App) -> HashSet<BlockId> {
        let view = self.list.viewport_bounds();
        let shown = self.shown.borrow();
        (self.list.logical_scroll_top().item_ix..=shown.len())
            .take_while(|&item| {
                let bounds = self.list.bounds_for_item(item);
                bounds.is_some_and(|bounds| bounds.top() < view.bottom())
            })
            .filter_map(|item| shown.block(item))
            .flat_map(|block| self.marks_of(block, cx).map(|(id, _)| id))
            .collect()
    }
}
