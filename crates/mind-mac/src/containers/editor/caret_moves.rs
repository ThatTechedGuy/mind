//! What: This file is responsible for the moves of the caret and the selection in the editor. They
//! are a click, a drag, the arrows, and the lines on the screen.
//! Why: the moves by character and by word are in `mind-editor`, but a click and the moves by
//! line need the layout of the text on the screen, thus the view does them.
//! How: methods of `EditorView` that put a new `Selection` in the view.

use super::*;

impl EditorView {
    /// The caret in block `block` nearest to `position`, and its side of a soft wrap.
    pub(super) fn caret_at(
        &self,
        block: usize,
        position: Point<Pixels>,
        cx: &App,
    ) -> Option<(Caret, bool)> {
        let layout = self.layouts.borrow().get(&block)?.clone();
        let text = self.note.read(cx).document().blocks()[block].text();
        let (offset, upstream) = caret_at(&layout, position, text);
        Some((Caret::new(block, offset), upstream))
    }

    /// Puts the caret in block `block` at the character nearest to the click, and takes the
    /// keyboard focus. A double-click selects a word, and a triple-click the paragraph. With
    /// Shift, the selection goes to the click.
    pub(super) fn click(
        &mut self,
        block: usize,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((caret, upstream)) = self.caret_at(block, event.position, cx) else {
            return;
        };
        let document = self.note.read(cx).document();
        let selection = match event.click_count {
            1 if event.modifiers.shift => Selection {
                head: caret,
                ..self.selection.unwrap_or(Selection::caret(caret))
            },
            1 => Selection::caret(caret),
            2 => Selection::word(caret, document),
            _ => Selection::paragraph(block, document),
        };
        self.select(selection, upstream, cx);
        self.start_text_drag();
        window.focus(&self.focus, cx);
    }

    /// Moves the head of the selection to the character in block `block` nearest to
    /// `position`, as a drag of the mouse does.
    pub(super) fn drag(&mut self, block: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(selection), Some((head, upstream))) =
            (self.selection, self.caret_at(block, position, cx))
        else {
            return;
        };
        if head != selection.head {
            self.select(Selection { head, ..selection }, upstream, cx);
        }
    }

    /// Selects `selection`, and scrolls the block of its head onto the screen after the next
    /// layout, and a cell of its head into the room of its table. `upstream` is the side of a
    /// soft wrap.
    pub(super) fn select(&mut self, selection: Selection, upstream: bool, cx: &mut Context<Self>) {
        self.selection = Some(selection);
        self.reveal_cell(selection.head.block, cx);
        // A caret ends the block selection.
        self.block_selection = None;
        self.marked = None;
        self.typed_style = None;
        self.upstream = upstream;
        self.goal_x = None;
        self.reveal
            .set(Some(self.shown.borrow().item(selection.head.block)));
        cx.notify();
    }

    /// Puts the caret at `caret`. With `extend`, as with Shift, the selection goes from its
    /// anchor to `caret`. `upstream` is the side of a soft wrap.
    pub(super) fn move_to(
        &mut self,
        caret: Caret,
        upstream: bool,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let anchor = match self.selection {
            Some(selection) if extend => selection.anchor,
            _ => caret,
        };
        self.select(
            Selection {
                anchor,
                head: caret,
            },
            upstream,
            cx,
        );
    }

    /// Moves the caret with `step`, a move of `mind-editor`. With `extend`, it moves the head
    /// of the selection.
    pub(super) fn step(
        &mut self,
        step: fn(Caret, &Document) -> Caret,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(caret) = self.caret() {
            let caret = step(caret, self.note.read(cx).document());
            self.move_to(caret, false, extend, cx);
        }
    }

    /// Moves the caret one character to the left, or to the right when `right` is true. When
    /// text is selected, the caret goes to the start or the end of the selection, as in
    /// TextEdit.
    pub(super) fn move_side(&mut self, right: bool, cx: &mut Context<Self>) {
        match self.selection {
            Some(selection) if !selection.is_empty() => {
                let (start, end) = selection.ordered();
                self.move_to(if right { end } else { start }, false, false, cx);
            }
            _ => self.step(if right { Caret::right } else { Caret::left }, false, cx),
        }
    }

    /// Moves the caret to the line below, or above when `down` is false, at the same x. From
    /// the last line of the document it goes to the end, and from the first line to the start,
    /// as in TextEdit. With `extend`, it moves the head of the selection.
    pub(super) fn move_line(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        let Some(caret) = self.caret() else {
            return;
        };
        let layouts = self.layouts.borrow();
        // The block of the caret is on the screen: each move scrolls it on.
        let Some(layout) = layouts.get(&caret.block) else {
            return;
        };
        let top = caret_top(layout, caret.offset, self.upstream);
        let x = self.goal_x.unwrap_or(top.x);
        let line = layout.line_height();
        // The middle of the line above or below.
        let y = if down {
            top.y + line * 1.5
        } else {
            top.y - line * 0.5
        };
        let bounds = layout.bounds();
        if y > bounds.top() && y < bounds.bottom() {
            let text = self.note.read(cx).document().blocks()[caret.block].text();
            let (offset, upstream) = caret_at(layout, point(x, y), text);
            drop(layouts);
            self.move_to(Caret::new(caret.block, offset), upstream, extend, cx);
            self.goal_x = Some(x);
            return;
        }
        drop(layouts);
        // The next block that holds text: the caret goes past a divider. A new paragraph
        // below a table changes the document first.
        let next = self.line_block(caret.block, down, extend, x, cx);
        let document = self.note.read(cx).document();
        let (target, upstream) = match next {
            Some(block) => {
                let layouts = self.layouts.borrow();
                edge_line_caret(&layouts, block, x, down, document.blocks())
            }
            None if down => (Caret::document_end(document), false),
            None => (Caret::document_start(document), false),
        };
        self.move_to(target, upstream, extend, cx);
        self.goal_x = Some(x);
    }

    /// Moves the caret to the start of its line on the screen, or to the end when `end` is
    /// true. With `extend`, it moves the head of the selection.
    pub(super) fn move_line_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
        let Some(caret) = self.caret() else {
            return;
        };
        let Some(layout) = self.layouts.borrow().get(&caret.block).cloned() else {
            return;
        };
        let text = self.note.read(cx).document().blocks()[caret.block].text();
        let top = caret_top(&layout, caret.offset, self.upstream);
        let y = top.y + layout.line_height() / 2.;
        let bounds = layout.bounds();
        let x = if end {
            bounds.right() + px(1.)
        } else {
            bounds.left() - px(1.)
        };
        let (offset, upstream) = caret_at(&layout, point(x, y), text);
        self.move_to(Caret::new(caret.block, offset), upstream, extend, cx);
    }
}
