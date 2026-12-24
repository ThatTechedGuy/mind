//! What: This file is responsible for ⌘F in the editor. It opens and closes the find bar, keeps the
//! matches, and goes from one match to the next.
//! Why: as in a browser, the user sees all the places of a text and goes through them with the
//! keyboard. A match can be in a closed toggle or in a hidden tab, and it must then show.
//! How: `mind_editor::find` gives the matches at each change of the text to find. An edit of the
//! note makes them old, and the next frame finds them again. The current match is the selection of
//! the editor, thus it has the look of selected text, and after Esc the user types over it. Enter
//! goes to the next match and ⇧Enter to the one before, and around at the ends.
//! `fold::reveal` opens the toggles and the tabs around a match, as a click on them does. Only Enter
//! does this: a part of a word that the user still types is also in other toggles. `scroll`
//! brings the line of the match onto the screen after the layout, because a long code block is
//! higher than the screen.

use gpui_kit::base::input::InputState;
use mind_editor::{find::Match, fold};

use super::*;
use crate::{
    components::{OnClick, find_bar::FindBar},
    theme::{FIND_BAR_ROOM, SPACE, SPACE_L},
};

/// The most frames that `scroll` takes: a long code block lays out the lines near the match only
/// after the first scroll.
const SCROLL_FRAMES: u8 = 4;

/// The caret at the start of the current match, until its line is on the screen, and the frames
/// that are left for the scroll.
pub(super) type ScrollTo = Rc<Cell<Option<(Caret, u8)>>>;

/// The state of the open find bar.
pub(super) struct Find {
    /// The input of the text to find.
    input: Entity<InputState>,
    /// The matches in the order of the page.
    matches: Vec<Match>,
    /// True after an edit, until the next frame finds the matches again.
    old: bool,
    /// The index of the current match.
    current: usize,
    /// Where the search starts when the text has no caret: the first block on the screen, or the last
    /// caret or match.
    start: Caret,
    /// The element that had the focus before the bar opened.
    focus: Option<FocusHandle>,
    /// The listener for the input.
    _events: Subscription,
}

impl Find {
    /// The bytes of each match in block `block`.
    fn in_block(&self, block: usize) -> Vec<Range<usize>> {
        let first = self.matches.partition_point(|found| found.block < block);
        self.matches[first..]
            .iter()
            .take_while(|found| found.block == block)
            .map(|found| found.range.clone())
            .collect()
    }

    /// Makes the first match after the caret of `selection` the current one, or else the first match
    /// of the page. With no caret, it goes from `start`.
    fn go_from(&mut self, selection: Option<Selection>) {
        self.start = selection.map_or(self.start, |selection| selection.ordered().0);
        let start = (self.start.block, self.start.offset);
        let first = self
            .matches
            .partition_point(|found| (found.block, found.range.start) < start);
        self.current = if first < self.matches.len() { first } else { 0 };
    }
}

impl EditorView {
    /// Opens the find bar. When it is open, its field gets the focus, with all its text selected.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = match &self.find {
            Some(find) => find.input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in page"));
                let events = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
                    InputEvent::Change => this.find_typed(cx),
                    InputEvent::PressEnter { shift, .. } => this.find_step(!shift, cx),
                    _ => {}
                });
                let top = self.shown.borrow().block(self.top.item_ix).unwrap_or(0);
                self.find = Some(Find {
                    input: input.clone(),
                    matches: Vec::new(),
                    old: false,
                    current: 0,
                    start: Caret::new(top, 0),
                    focus: window.focused(cx),
                    _events: events,
                });
                input
            }
        };
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        cx.notify();
    }

    /// Closes the bar. The text gets the focus with the current match selected. With no match, the
    /// focus goes back to where it was.
    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = self.find.take() else {
            return;
        };
        match find.focus.filter(|_| find.matches.is_empty()) {
            Some(focus) => window.focus(&focus, cx),
            None => window.focus(&self.focus, cx),
        }
        cx.notify();
    }

    /// Finds the text of the input, and goes to the first match after the start. For a hidden match,
    /// it scrolls to the closed toggle or the tabs around it.
    fn find_typed(&mut self, cx: &mut Context<Self>) {
        self.find_again(cx);
        let Some(find) = &self.find else {
            return;
        };
        let Some(block) = find.matches.get(find.current).map(|found| found.block) else {
            return;
        };
        let document = self.note.read(cx).document();
        if fold::reveal(document, block).is_empty() {
            return self.show_match(cx);
        }
        let shown = document.shown_block(block);
        self.reveal.set(Some(self.shown.borrow().item(shown)));
        // The match before is not the current one, thus the text typed after Esc must not replace it.
        let start = |selection: Selection| Selection::caret(selection.ordered().0);
        self.selection = self.selection.map(start);
    }

    /// Finds the matches in the text of now. The current match is the first one after the caret, or
    /// after the start when there is no caret.
    fn find_again(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        let text = find.input.read(cx).value();
        find.matches = mind_editor::find::find(self.note.read(cx).document(), &text);
        find.old = false;
        find.go_from(self.selection);
        cx.notify();
    }

    /// Goes to the next match, or to the one before, and around at the ends. After a click or an
    /// edit in the text, it goes from the caret. When typing did not show the current match, because
    /// it is hidden, Enter goes to that match, and ⇧Enter to the one before it.
    fn find_step(&mut self, next: bool, cx: &mut Context<Self>) {
        let Some(find) = self.find.as_mut().filter(|find| !find.matches.is_empty()) else {
            return;
        };
        let count = find.matches.len();
        let mut step = if next { 1 } else { count - 1 };
        let found = &find.matches[find.current];
        let shown = Selection {
            anchor: Caret::new(found.block, found.range.start),
            head: Caret::new(found.block, found.range.end),
        };
        if self.selection != Some(shown) {
            find.go_from(self.selection);
            // The first match after the caret is the next one.
            step = if next { 0 } else { step };
        }
        find.current = (find.current + step) % count;
        self.show_match(cx);
    }

    /// Selects the current match, opens the toggles and the tabs that hide it, and scrolls to it.
    fn show_match(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        let Some(found) = find.matches.get(find.current).cloned() else {
            return;
        };
        find.start = Caret::new(found.block, found.range.start);
        let start = find.start;
        // The ops change only the kinds of the blocks, thus the matches stay correct.
        let ops = fold::reveal(self.note.read(cx).document(), found.block);
        self.apply(ops, cx);
        let head = Caret::new(found.block, found.range.end);
        let anchor = start;
        self.select(Selection { anchor, head }, false, cx);
        self.scroll_to.set(Some((start, SCROLL_FRAMES)));
    }

    /// Shows the block `id`, as a match shows: it opens the toggles and the tabs that hide it, puts the caret
    /// at its end, scrolls to it, and takes the keys. Thus Enter adds a line after it, and keeps its words. A
    /// block that is gone changes nothing.
    pub fn show_block(&mut self, id: BlockId, window: &mut Window, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let Some(block) = document.index_of(id) else {
            return;
        };
        let (ops, end) = (
            fold::reveal(document, block),
            document.blocks()[block].text().len(),
        );
        self.apply(ops, cx);
        self.select(Selection::caret(Caret::new(block, end)), false, cx);
        self.scroll_to
            .set(Some((Caret::new(block, 0), SCROLL_FRAMES)));
        window.focus(&self.focus, cx);
    }

    /// Tells the bar that the text of the note changed.
    pub(super) fn find_edited(&mut self) {
        if let Some(find) = &mut self.find {
            find.old = true;
        }
    }

    /// The bytes of the matches in block `block`, which get a mark.
    pub(super) fn found_in(&self, block: usize) -> Vec<Range<usize>> {
        self.find
            .as_ref()
            .map_or_else(Vec::new, |find| find.in_block(block))
    }

    /// Scrolls the line at `scroll_to` onto the screen. It runs after the list laid out its rows.
    /// `moved` is true when the list got a new place after that.
    pub(super) fn scroll_to_match(
        list: &ListState,
        scroll_to: &ScrollTo,
        layouts: &RefCell<HashMap<usize, text_layout::BlockLayout>>,
        moved: bool,
        window: &mut Window,
    ) {
        let Some((at, frames)) = scroll_to.take() else {
            return;
        };
        let view = list.viewport_bounds();
        // The find bar must not cover the match.
        let first = view.top() + FIND_BAR_ROOM.to_pixels(window.rem_size());
        // When the list just moved, the places of this frame are old.
        if let Some(layout) = layouts.borrow().get(&at.block).filter(|_| !moved) {
            let top = caret_top(layout, at.offset, false).y;
            let bottom = top + layout.line_height();
            if top < first {
                list.scroll_by(top - first);
            } else if bottom > view.bottom() {
                list.scroll_by(bottom - view.bottom());
            }
        }
        if frames > 1 {
            scroll_to.set(Some((at, frames - 1)));
            window.on_next_frame(|window, _| window.refresh());
        }
    }

    /// The find bar at the top right of the page, or `None` when it is closed.
    pub(super) fn find_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.find.as_ref()?.old {
            self.find_again(cx);
        }
        let find = self.find.as_ref()?;
        let on = |run: fn(&mut Self, &mut Window, &mut Context<Self>)| -> OnClick {
            let view = cx.weak_entity();
            Rc::new(move |window, cx| {
                let _ = view.update(cx, |view, cx| run(view, window, cx));
            })
        };
        let typed = !find.input.read(cx).value().is_empty();
        let bar = FindBar {
            input: find.input.clone(),
            count: typed.then_some((find.current + 1, find.matches.len())),
            on_previous: on(|view, _, cx| view.find_step(false, cx)),
            on_next: on(|view, _, cx| view.find_step(true, cx)),
            on_close: on(Self::close_find),
        };
        let bar = div()
            .absolute()
            .top(SPACE)
            .left(SPACE_L)
            .right(SPACE_L)
            .flex()
            .justify_end()
            // The input does not use Esc, and sends it up to this element.
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_find(window, cx)))
            .child(bar);
        Some(bar.into_any_element())
    }
}
