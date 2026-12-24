//! What: This file is responsible for the marks on the blocks. The mark of a block that an assistant changed
//! shows until the user looks at the block. The mark of a line with both versions of the same words, after a
//! merge of sync, shows until the user changes its words.
//! Why: the user must find the change in a long note. A mark that never goes away would tell nothing. Two
//! versions of the same words need a choice of the user, thus a look does not end that mark.
//! How: the library has the marks. While the note has marks of assistants, a timer runs. A marked block that
//! is on the screen at two ticks in a row, in the active window, is seen. A tick asks for a new frame, thus
//! the next tick knows whether the note still draws: the note of a tab in the background does not. A row of
//! a table shows the marks of its cells. The library ends the mark of the same words when the note changes
//! the words of its line.

use std::{collections::HashSet, time::Duration};

use super::*;
use crate::{components::change_bar::ChangeBar, theme::PURPLE};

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

    /// The bar of block `block`: the mark of the same words of two devices, or the mark of the assistant that
    /// changed it.
    pub(super) fn bar(&self, block: usize, cx: &App) -> Option<ChangeBar> {
        let library = self.library.read(cx);
        let document = self.note.read(cx).document();
        let end = match document.blocks()[block].kind() == BlockKind::TableRow {
            true => document.children_end(block),
            false => block + 1,
        };
        // An old version of the note has the blocks of now, but the marks are not a part of it.
        let met = self.backlinks.is_some()
            && document.blocks()[block..end]
                .iter()
                .any(|block| library.is_met(block.id()));
        if met {
            return Some(ChangeBar {
                label: "Both versions of the same words are in this line".into(),
                colour: PURPLE,
            });
        }
        let (_, author) = self.marks_of(block, cx).next()?;
        Some(ChangeBar {
            label: format!("Changed by {author}").into(),
            colour: Theme::global(cx).palette().accent,
        })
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
