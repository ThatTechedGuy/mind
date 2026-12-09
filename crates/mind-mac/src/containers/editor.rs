//! What: the view of an open note: its title, then its paragraphs, in one column that scrolls.
//! Why: a note can have 10,000 paragraphs, and the window must still draw at 120 fps. Thus
//! the view must not lay out or draw the paragraphs that are not on the screen.
//! How: a GPUI `list`. It asks this view for an item only when that item comes on the screen,
//! keeps the height of each item that it measured, and keeps the shaped text from one frame to
//! the next. Item 0 is the title, thus the title scrolls with the text, as in Notion. Each
//! other item is one block of the document.
//!
//! The title is a GPUI Kit text input. Each change of its text goes out as a `TitleEdited`
//! event, and the tabs view tells the rest of the window and the database.
//!
//! The text is a `Note`, which all the views of the note share. A key makes an `Op`, and the
//! note does it, saves it, and tells each view which block changed. The view then measures
//! only that block again, and the blocks that a split makes or a join removes. Enter splits a
//! block at the caret, and Backspace at the start of a block joins it to the block before. Each block is a GPUI `StyledText`; its layout of the last frame gives
//! the caret for a click, and the place of the caret. The view takes the keys of the GPUI Kit
//! text inputs, thus the editing keys are the same as in the title. The text input of macOS
//! sees the block of the caret as its text, with offsets in UTF-16. While macOS composes a
//! character, such as "é" from ⌥E and E, the view keeps the range of the marked text and
//! underlines it. The next text from macOS replaces the marked text.
//!
//! The view keeps a `Selection`, and its head is the caret. A drag, a double-click (a word), a
//! triple-click (a paragraph), Shift with the moves, and ⌘A select text. The block text shows
//! the selection as a highlight. Typed text, Enter, and Backspace first remove the selected
//! text.
//!
//! ⌘C puts the selected text on the clipboard as plain text, with a line break between two
//! paragraphs, and ⌘X also removes it. ⌘V puts each line of the clipboard text into its own
//! paragraph. ⌘Z and ⇧⌘Z use the undo history of the note. The keys of the GPUI Kit text
//! inputs send these actions, thus the view handles them, and the title input keeps its own.
//!
//! `mind-editor` moves the caret by character and by word. The moves by line need the layout
//! on the screen, thus the view does them: ↑ and ↓ go to the same x on the line above or
//! below, also in the next block, and ⌘← and ⌘→ go to the ends of the line on the screen.
//! At a soft wrap, one offset is the end of a line and the start of the next. The view keeps
//! which of the two the caret is at, as TextEdit does.
//!
//! The list gives each block that it did not measure an estimated height, thus the scrollbar
//! shows the full note. But the list forgets the estimates when its width changes, also at the
//! first frame. Then a block that it did not measure has no height: the scrollbar shows only
//! the measured blocks, and a fast scroll stops at the last of them. Thus, after each width
//! change, the view gives the estimates back. To measure all the blocks one time is not a fix:
//! for 10,000 blocks, it takes one frame of about half a second when the note opens.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, HighlightStyle, ListAlignment, ListState,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Rems, Rgba, StyledText,
    Subscription, TestSupportExt as _, TextLayout, UTF16Selection, UnderlineStyle, Window,
    base::{
        actions::{SelectDown, SelectLeft, SelectRight, SelectUp},
        input::{
            Backspace, Copy, Cut, Enter, InputEvent, InputState, MoveDown, MoveEnd, MoveHome,
            MoveLeft, MoveRight, MoveToEnd, MoveToNextWord, MoveToPreviousWord, MoveToStart,
            MoveUp, Paste, Redo, SelectAll, SelectToEnd, SelectToEndOfLine, SelectToNextWordEnd,
            SelectToPreviousWordStart, SelectToStart, SelectToStartOfLine, Undo,
        },
    },
    canvas,
    component::scroll::Scrollbar,
    div, fill, list, point,
    prelude::*,
    px, size,
};
use mind_editor::{Block, BlockId, Caret, Document, Op, Selection, utf16};

use crate::{
    components::{UNTITLED, scroll_fades::scroll_fades},
    services::note::{Edited, Note},
    theme::{
        BLOCK_GAP, BLOCK_PADDING_X, BLOCK_PADDING_Y, LINE_BODY, LINE_TITLE, PAGE_MIN_SIDE_PADDING,
        PAGE_TEXT_WIDTH, PAGE_TITLE_TOP, SPACE_2XL, SPACE_M, TEXT_BODY, TEXT_TITLE, Theme,
        WEIGHT_BOLD, WEIGHT_REGULAR,
    },
};

/// The height that the list gives a block before it measures it: one line of text with the
/// padding and the gap. With it, the scrollbar has a good size from the first frame. The list
/// puts the real height in its place when the block comes on the screen. `rem_size` gives the
/// zoom.
fn block_height_estimate(rem_size: Pixels) -> Pixels {
    (LINE_BODY + BLOCK_PADDING_Y * 2. + BLOCK_GAP).to_pixels(rem_size)
}

/// The height above and below the screen that the list also lays out. Then a block is ready
/// before it scrolls on, and a fast scroll shows no empty space.
const OVERDRAW: Pixels = px(400.);

/// The space between the title and the first block.
const TITLE_GAP: Rems = SPACE_M;

/// The width of the caret.
const CARET_WIDTH: Pixels = px(2.);

/// The key context of the GPUI Kit text inputs. With it, the view gets the same editing keys.
const INPUT_CONTEXT: &str = "Input";

/// The event of a change of the title text: the new title.
#[derive(Debug, Clone)]
pub struct TitleEdited(pub String);

/// The view of one open note. The tabs view makes a new one for each note that opens.
pub struct EditorView {
    /// The title of the note, as the user edits it.
    title: Entity<InputState>,
    /// The text of the note. All the views of the note share it.
    note: Entity<Note>,
    /// The selected text, when the user clicked in the text. Its head is the caret, where
    /// typed text goes.
    selection: Option<Selection>,
    /// The byte range of the marked text in the block of the caret: the text that the input
    /// method of macOS still composes.
    marked: Option<Range<usize>>,
    /// At a soft wrap, true when the caret is at the end of the upper line, not at the start
    /// of the lower line.
    upstream: bool,
    /// The x of the caret when ↑ or ↓ started. The next ↑ or ↓ goes to it, thus the caret
    /// keeps its column over a short line.
    goal_x: Option<Pixels>,
    /// The keyboard focus of the text.
    focus: FocusHandle,
    /// The text layout of each block in the last frame, by the index of the block. It gives
    /// the caret for a click, and the place of the caret.
    layouts: Rc<RefCell<HashMap<usize, TextLayout>>>,
    /// The scroll position and the measured heights of the items. The list and the scrollbar
    /// share it.
    list: ListState,
    /// The width of the list and the size of a rem when the view last gave it the estimated
    /// heights. The list forgets them when its width changes, and a new zoom changes them.
    estimates_for: Rc<Cell<Option<(Pixels, Pixels)>>>,
    /// Gives the background behind the view, which the fades at its edges have. The tabs and
    /// the side peek can have different backgrounds.
    background: fn(&Theme) -> Rgba,
    /// The listener for changes of the title text.
    _title_edits: Subscription,
    /// The listener for changes of the text.
    _note_edits: Subscription,
}

impl EditorView {
    /// Makes the view of a note with this title and the text in `note`, on the background
    /// that `background` gives.
    pub fn new(
        title: &str,
        note: Entity<Note>,
        background: fn(&Theme) -> Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // As in Notion, a note with no title shows "Untitled" in a pale colour.
        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(UNTITLED)
                .default_value(title.to_owned())
        });
        let title_edits = cx.subscribe(&title, |_, title, event, cx| {
            if let InputEvent::Change = event {
                cx.emit(TitleEdited(title.read(cx).value().to_string()));
                // The label of the title item shows the new text.
                cx.notify();
            }
        });
        // The event comes after the change, thus the view that made a change already changed
        // its own list. The other views change their lists and keep their carets at their
        // places in the text.
        let note_edits = cx.subscribe(&note, |this, _, edit: &Edited, cx| {
            if edit.by != cx.entity_id() {
                this.show_edit(&edit.op, edit.block);
                this.selection = this.selection.map(|s| s.after(&edit.op, edit.block));
                cx.notify();
            }
        });
        // One item for the title, and one for each block.
        let blocks = note.read(cx).document().blocks().len();
        let list = ListState::new(blocks + 1, ListAlignment::Top, OVERDRAW)
            .with_uniform_item_height(block_height_estimate(window.rem_size()));
        Self {
            title,
            note,
            selection: None,
            marked: None,
            upstream: false,
            goal_x: None,
            focus: cx.focus_handle(),
            layouts: Rc::default(),
            list,
            estimates_for: Rc::default(),
            background,
            _title_edits: title_edits,
            _note_edits: note_edits,
        }
    }

    /// The caret: the head of the selection.
    fn caret(&self) -> Option<Caret> {
        self.selection.map(|selection| selection.head)
    }

    /// The caret in block `block` nearest to `position`, and its side of a soft wrap.
    fn caret_at(&self, block: usize, position: Point<Pixels>, cx: &App) -> Option<(Caret, bool)> {
        let layout = self.layouts.borrow().get(&block)?.clone();
        let text = self.note.read(cx).document().blocks()[block].text();
        let (offset, upstream) = caret_at(&layout, position, text);
        Some((Caret::new(block, offset), upstream))
    }

    /// Puts the caret in block `block` at the character nearest to the click, and takes the
    /// keyboard focus. A double-click selects a word, and a triple-click the paragraph. With
    /// Shift, the selection goes to the click.
    fn click(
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
        window.focus(&self.focus, cx);
    }

    /// Moves the head of the selection to the character in block `block` nearest to
    /// `position`, as a drag of the mouse does.
    fn drag(&mut self, block: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(selection), Some((head, upstream))) =
            (self.selection, self.caret_at(block, position, cx))
        else {
            return;
        };
        if head != selection.head {
            self.select(Selection { head, ..selection }, upstream, cx);
        }
    }

    /// Selects `selection`, and scrolls the block of its head onto the screen. `upstream` is
    /// the side of a soft wrap.
    fn select(&mut self, selection: Selection, upstream: bool, cx: &mut Context<Self>) {
        self.selection = Some(selection);
        self.marked = None;
        self.upstream = upstream;
        self.goal_x = None;
        self.list.scroll_to_reveal_item(selection.head.block + 1);
        cx.notify();
    }

    /// Puts the caret at `caret`. With `extend`, as with Shift, the selection goes from its
    /// anchor to `caret`. `upstream` is the side of a soft wrap.
    fn move_to(&mut self, caret: Caret, upstream: bool, extend: bool, cx: &mut Context<Self>) {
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
    fn step(&mut self, step: fn(Caret, &Document) -> Caret, extend: bool, cx: &mut Context<Self>) {
        if let Some(caret) = self.caret() {
            let caret = step(caret, self.note.read(cx).document());
            self.move_to(caret, false, extend, cx);
        }
    }

    /// Moves the caret one character to the left, or to the right when `right` is true. When
    /// text is selected, the caret goes to the start or the end of the selection, as in
    /// TextEdit.
    fn move_side(&mut self, right: bool, cx: &mut Context<Self>) {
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
    fn move_line(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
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
        let document = self.note.read(cx).document();
        let blocks = document.blocks();
        let (target, upstream) = if y > bounds.top() && y < bounds.bottom() {
            let text = blocks[caret.block].text();
            let (offset, upstream) = caret_at(layout, point(x, y), text);
            (Caret::new(caret.block, offset), upstream)
        } else if down && caret.block + 1 < blocks.len() {
            let block = caret.block + 1;
            edge_line_caret(&layouts, block, x, true, blocks)
        } else if !down && caret.block > 0 {
            let block = caret.block - 1;
            edge_line_caret(&layouts, block, x, false, blocks)
        } else if down {
            (Caret::document_end(document), false)
        } else {
            (Caret::default(), false)
        };
        drop(layouts);
        self.move_to(target, upstream, extend, cx);
        self.goal_x = Some(x);
    }

    /// Moves the caret to the start of its line on the screen, or to the end when `end` is
    /// true. With `extend`, it moves the head of the selection.
    fn move_line_edge(&mut self, end: bool, extend: bool, cx: &mut Context<Self>) {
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

    /// Replaces the text in `range` of the block of the caret with `new`, and puts the caret
    /// after it. `range` is in UTF-16, as macOS gives it; `None` is the marked text, or else
    /// the selection. With `mark`, `new` becomes the marked text, and `selected`, a UTF-16
    /// range in `new`, is the selection after the change.
    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        mark: bool,
        selected: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        let Some(mut caret) = self.caret() else {
            return;
        };
        if range.is_none() && self.marked.is_none() {
            caret = self.delete_selection(cx).unwrap_or(caret);
        }
        let block = &self.note.read(cx).document().blocks()[caret.block];
        let (id, text) = (block.id(), block.text());
        let range = match range {
            Some(range) => {
                utf16::byte_offset(text, range.start)..utf16::byte_offset(text, range.end)
            }
            None => self.marked.clone().unwrap_or(caret.offset..caret.offset),
        };
        let old = text[range.clone()].to_owned();
        // A block has no line breaks. Enter makes a new block.
        let new: String = new.chars().filter(|c| !matches!(c, '\n' | '\r')).collect();
        let at = |offset| Caret::new(caret.block, range.start + offset);
        let selected = selected.map_or(new.len()..new.len(), |selected| {
            utf16::byte_offset(&new, selected.start)..utf16::byte_offset(&new, selected.end)
        });
        self.selection = Some(Selection {
            anchor: at(selected.start),
            head: at(selected.end),
        });
        self.marked = (mark && !new.is_empty()).then(|| range.start..range.start + new.len());
        self.upstream = false;
        let by = cx.entity_id();
        self.note.update(cx, |note, cx| {
            if !old.is_empty() {
                let at = range.start;
                note.edit(
                    Op::DeleteText {
                        block: id,
                        at,
                        text: old,
                    },
                    by,
                    cx,
                );
            }
            if !new.is_empty() {
                let at = range.start;
                note.edit(
                    Op::InsertText {
                        block: id,
                        at,
                        text: new,
                    },
                    by,
                    cx,
                );
            }
        });
        self.list.remeasure_items(caret.block + 1..caret.block + 2);
        cx.notify();
    }

    /// Does `op`, which this view made, and puts the caret at `caret`.
    fn edit(&mut self, op: Op, caret: Caret, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        let block = self
            .note
            .update(cx, |note, cx| note.edit(op.clone(), by, cx));
        self.show_edit(&op, block);
        self.move_to(caret, false, false, cx);
    }

    /// Removes the selected text, and returns the caret at its place. `None` when the view has
    /// no caret.
    fn delete_selection(&mut self, cx: &mut Context<Self>) -> Option<Caret> {
        let selection = self.selection?;
        let ops = selection.delete(self.note.read(cx).document());
        self.apply(ops, cx);
        let caret = selection.ordered().0;
        self.selection = Some(Selection::caret(caret));
        Some(caret)
    }

    /// Does `ops`, which this view made, in their order.
    fn apply(&mut self, ops: Vec<Op>, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        for op in ops {
            let block = self
                .note
                .update(cx, |note, cx| note.edit(op.clone(), by, cx));
            self.show_edit(&op, block);
        }
    }

    /// Puts the selected text on the clipboard as plain text. With `cut`, it also removes the
    /// text.
    fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.filter(|selection| !selection.is_empty()) else {
            return;
        };
        let text = selection.text(self.note.read(cx).document());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if cut && let Some(caret) = self.delete_selection(cx) {
            self.move_to(caret, false, false, cx);
        }
    }

    /// Replaces the selection with the text on the clipboard. Each line of the text after the
    /// first becomes a new paragraph.
    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(selection), Some(text)) = (
            self.selection,
            cx.read_from_clipboard().and_then(|item| item.text()),
        ) else {
            return;
        };
        let (ops, caret) = selection.paste(&text, self.note.read(cx).document());
        self.apply(ops, cx);
        self.move_to(caret, false, false, cx);
    }

    /// Undoes the last change to the note, or with `redo`, does the last undone change again.
    /// The caret goes to the place of the change. The title input has its own undo.
    fn undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        let by = cx.entity_id();
        let done = self.note.update(cx, |note, cx| note.undo(redo, by, cx));
        for (op, block) in &done {
            self.show_edit(op, *block);
        }
        if let Some((op, block)) = done.last() {
            self.move_to(Caret::end_of(op, *block), false, false, cx);
        }
    }

    /// Changes the list for `op`, which changed block `block`: a block that changed gets a
    /// new height, and a split or a join adds or removes an item. Item 0 is the title, thus
    /// block `n` is item `n + 1`.
    fn show_edit(&self, op: &Op, block: usize) {
        let item = block + 1;
        match op {
            Op::SplitBlock { .. } => self.list.splice(item + 1..item + 1, 1),
            Op::JoinBlocks { .. } => self.list.splice(item + 1..item + 2, 0),
            Op::InsertText { .. } | Op::DeleteText { .. } => {}
        }
        self.list.remeasure_items(item..item + 1);
    }

    /// Cuts the block at the caret into two blocks, and puts the caret at the start of the
    /// second, as Enter does.
    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(caret) = self.delete_selection(cx) else {
            return;
        };
        let block = self.note.read(cx).document().blocks()[caret.block].id();
        let op = Op::SplitBlock {
            block,
            at: caret.offset,
            new: BlockId::new(),
        };
        self.edit(op, Caret::new(caret.block + 1, 0), cx);
    }

    /// Removes the character before the caret. At the start of a block, it joins the block to
    /// the block before it. When text is selected, it removes that text.
    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.selection else {
            return;
        };
        if !selection.is_empty() {
            let caret = self.delete_selection(cx).unwrap_or(selection.head);
            self.move_to(caret, false, false, cx);
            return;
        }
        let caret = selection.head;
        let document = self.note.read(cx).document();
        if caret.offset == 0 && caret.block > 0 {
            let first = &document.blocks()[caret.block - 1];
            let op = Op::JoinBlocks {
                block: first.id(),
                at: first.text().len(),
                second: document.blocks()[caret.block].id(),
            };
            let caret = Caret::new(caret.block - 1, first.text().len());
            self.edit(op, caret, cx);
            return;
        }
        let start = caret.left(document);
        if start.block == caret.block && start.offset < caret.offset {
            let text = self.note.read(cx).document().blocks()[caret.block].text();
            let utf16 = |offset| utf16::utf16_offset(text, offset);
            let range = utf16(start.offset)..utf16(caret.offset);
            self.replace(Some(range), "", false, None, cx);
        }
    }

    /// The text of the block of the caret, which macOS sees as the text of the input.
    fn caret_text<'a>(&self, cx: &'a Context<Self>) -> Option<(Caret, &'a str)> {
        let caret = self.caret()?;
        let text = self.note.read(cx).document().blocks()[caret.block].text();
        Some((caret, text))
    }

    /// Shows `title` in the title input, such as after the user renamed the note in the
    /// sidebar. When the input already shows it, the caret and the undo history stay.
    pub fn set_title(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |input, cx| {
            if input.value() != title {
                input.set_value(title.to_owned(), window, cx);
            }
        });
        cx.notify();
    }

    /// Scrolls to the title, focuses it, and selects all of it, thus typing replaces it.
    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list.scroll_to_reveal_item(0);
        self.title.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }

    /// Gives the estimated heights back to the list when its width or the zoom changed since
    /// the last time. It runs in each frame, after the list laid out its items.
    fn keep_estimates(
        list: &ListState,
        estimates_for: &Cell<Option<(Pixels, Pixels)>>,
        window: &mut Window,
    ) {
        let now = (list.viewport_bounds().size.width, window.rem_size());
        if estimates_for.replace(Some(now)) == Some(now) {
            return;
        }
        // At a new width, the list forgot all its heights, thus nothing more is lost. At a new
        // zoom, all its heights are wrong. The reset also moves the list to the top, thus the
        // view puts it back.
        let top = list.logical_scroll_top();
        list.reset_with_uniform_height(list.item_count(), block_height_estimate(now.1));
        list.scroll_to(top);
        // After a reset, the list ignores the scroll wheel until it lays out again, and an
        // idle window does not lay out. This frame is already drawing, thus a refresh now does
        // nothing: the view asks for one more frame.
        window.on_next_frame(|window, _| window.refresh());
    }

    /// The highlight of block `block`, which has `len` bytes: the underline of the marked text,
    /// or else the selected text on `selection`, the colour of the selection.
    fn highlight(
        &self,
        block: usize,
        len: usize,
        selection: Rgba,
    ) -> Option<(Range<usize>, HighlightStyle)> {
        let in_caret_block = self.caret().is_some_and(|caret| caret.block == block);
        if let Some(marked) = self.marked.clone().filter(|_| in_caret_block) {
            let underline = UnderlineStyle {
                thickness: px(1.),
                ..UnderlineStyle::default()
            };
            return Some((
                marked,
                HighlightStyle {
                    underline: Some(underline),
                    ..HighlightStyle::default()
                },
            ));
        }
        let range = self.selection?.in_block(block, len)?;
        (!range.is_empty()).then(|| {
            (
                range,
                HighlightStyle {
                    background_color: Some(selection.into()),
                    ..HighlightStyle::default()
                },
            )
        })
    }

    /// Makes item `index` of the list. The list calls it only for the items on the screen.
    fn item(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // The item fills the width of the list, and its content is in the centre, as wide as
        // the text column. `min_w_0` lets a long word wrap and not make the column wider.
        let column = div().flex_1().min_w_0().max_w(PAGE_TEXT_WIDTH);
        let content = match index.checked_sub(1) {
            None => column
                .id("page-title")
                .pb(TITLE_GAP)
                .px(BLOCK_PADDING_X)
                .font_family(Theme::global(cx).fonts().heading)
                .text_size(TEXT_TITLE)
                .line_height(LINE_TITLE)
                .font_weight(WEIGHT_BOLD)
                .child(self.title.clone())
                .test_support()
                // The tests read the title from the label. An empty label means no title.
                .aria_label(self.title.read(cx).value())
                .into_any_element(),
            Some(block) => {
                let text = self.note.read(cx).document().blocks()[block]
                    .text()
                    .to_owned();
                let palette = Theme::global(cx).palette();
                let styled = StyledText::new(text.clone()).with_highlights(self.highlight(
                    block,
                    text.len(),
                    palette.text_selection,
                ));
                let layout = styled.layout().clone();
                self.layouts.borrow_mut().insert(block, layout.clone());
                // A selection hides the caret, as in TextEdit.
                let caret = self
                    .selection
                    .filter(|selection| selection.is_empty() && self.focus.is_focused(window))
                    .map(|selection| selection.head)
                    .filter(|caret| caret.block == block);
                let upstream = self.upstream;
                let color = palette.content_primary;
                column
                    .id(("block", block as u64))
                    .py(BLOCK_PADDING_Y)
                    .px(BLOCK_PADDING_X)
                    // An empty paragraph still gets the height of one line.
                    .min_h(LINE_BODY)
                    .child(styled)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.click(block, event, window, cx);
                        }),
                    )
                    .on_mouse_move(
                        cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                            if event.dragging() && this.focus.is_focused(window) {
                                this.drag(block, event.position, cx);
                            }
                        }),
                    )
                    // The caret paints after the text has its layout of this frame.
                    .when_some(caret, |this, caret| {
                        this.child(
                            canvas(
                                |_, _, _| {},
                                move |_, (), window, _| {
                                    let top = caret_top(&layout, caret.offset, upstream);
                                    let size = size(CARET_WIDTH, layout.line_height());
                                    window.paint_quad(fill(Bounds::new(top, size), color));
                                },
                            )
                            .absolute()
                            .size_0(),
                        )
                    })
                    .test_support()
                    .aria_label(text)
                    .into_any_element()
            }
        };
        // The space above the title and the space after the last block are parts of the
        // items, not padding of the list. The list puts its padding inside the window edge, and
        // does not always draw a block that scrolls into it: the top block flickered.
        let last = self.note.read(cx).document().blocks().len();
        div()
            .w_full()
            .flex()
            .justify_center()
            .when(index == 0, |this| this.pt(PAGE_TITLE_TOP))
            .when(index > 0, |this| this.pb(BLOCK_GAP))
            // Space after the last block, thus it does not touch the bottom of the window.
            .when(index == last, |this| this.pb(SPACE_2XL * 2.))
            .child(content)
            .into_any_element()
    }
}

// Lets the tabs view listen for `TitleEdited`.
impl EventEmitter<TitleEdited> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The list asks for the blocks on the screen again in this frame.
        self.layouts.borrow_mut().clear();
        let view = cx.entity();
        let focus = self.focus.clone();
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let background = (self.background)(theme);
        let fonts = theme.fonts();
        // The theme can have changed since the last render.
        self.title
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        div()
            .id("editor")
            .key_context(INPUT_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy(false, cx)))
            .on_action(cx.listener(|this, _: &Cut, _, cx| this.copy(true, cx)))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(false, cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.undo(true, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.move_side(false, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.move_side(true, cx)))
            .on_action(cx.listener(|this, _: &MoveToPreviousWord, _, cx| {
                this.step(Caret::word_left, false, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveToNextWord, _, cx| {
                this.step(Caret::word_right, false, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveToStart, _, cx| {
                this.step(|_, _| Caret::default(), false, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveToEnd, _, cx| {
                this.step(|_, document| Caret::document_end(document), false, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.move_line(false, false, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.move_line(true, false, cx)))
            .on_action(cx.listener(|this, _: &MoveHome, _, cx| {
                this.move_line_edge(false, false, cx);
            }))
            .on_action(cx.listener(|this, _: &MoveEnd, _, cx| {
                this.move_line_edge(true, false, cx);
            }))
            // Shift with a move moves only the head of the selection.
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.step(Caret::left, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.step(Caret::right, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToPreviousWordStart, _, cx| {
                this.step(Caret::word_left, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToNextWordEnd, _, cx| {
                this.step(Caret::word_right, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToStart, _, cx| {
                this.step(|_, _| Caret::default(), true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToEnd, _, cx| {
                this.step(|_, document| Caret::document_end(document), true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectUp, _, cx| this.move_line(false, true, cx)))
            .on_action(cx.listener(|this, _: &SelectDown, _, cx| this.move_line(true, true, cx)))
            .on_action(cx.listener(|this, _: &SelectToStartOfLine, _, cx| {
                this.move_line_edge(false, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectToEndOfLine, _, cx| {
                this.move_line_edge(true, true, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if this.selection.is_some() {
                    let all = Selection::all(this.note.read(cx).document());
                    this.select(all, false, cx);
                }
            }))
            .relative()
            .size_full()
            // The text style of the blocks. The items inherit it.
            .font_family(fonts.body)
            .text_size(TEXT_BODY)
            .line_height(LINE_BODY)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            .child(
                // `processor` lets the list call `item` on this view when it lays out.
                list(
                    self.list.clone(),
                    cx.processor(|this, index: usize, window, cx| this.item(index, window, cx)),
                )
                .size_full()
                .px(PAGE_MIN_SIDE_PADDING),
            )
            // A canvas lays out after the list, which is before it in the tree, thus here the
            // list has its width of this frame.
            .child({
                let list = self.list.clone();
                let estimates_for = self.estimates_for.clone();
                canvas(
                    move |_, window, _| Self::keep_estimates(&list, &estimates_for, window),
                    // The text input of macOS sends the typed text to this view while it has
                    // the focus.
                    move |bounds, (), window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                    },
                )
                .absolute()
                .size_0()
            })
            .child(scroll_fades(&self.list, background))
            // As the scrollbars of macOS, it shows while the page scrolls.
            .child(Scrollbar::vertical(&self.list))
            .test_support()
    }
}

/// The offset in `text`, which has `layout`, of the character boundary nearest to `at`.
fn offset_at(layout: &TextLayout, at: Point<Pixels>, text: &str) -> usize {
    // `Err` is a point outside the text, such as after the end of a line. It gives the nearest
    // offset also.
    let offset = layout
        .index_for_position(at)
        .unwrap_or_else(|nearest| nearest);
    text.floor_char_boundary(offset)
}

/// The caret nearest to `at` in `text`, which has `layout`, and its side of a soft wrap: true
/// when `at` is on the line that the wrap ends.
fn caret_at(layout: &TextLayout, at: Point<Pixels>, text: &str) -> (usize, bool) {
    let offset = offset_at(layout, at, text);
    let upstream =
        wraps_at(layout, offset) && at.y < caret_top(layout, offset, true).y + layout.line_height();
    (offset, upstream)
}

/// Whether the text of `layout` wraps at `offset`: the end of one line on the screen and the
/// start of the next.
fn wraps_at(layout: &TextLayout, offset: usize) -> bool {
    layout.line_layouts().iter().any(|line| {
        line.wrap_boundaries.iter().any(|wrap| {
            line.unwrapped_layout.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index == offset
        })
    })
}

/// The caret at `x` on the first line of block `block`, or on its last line when `first` is
/// false. A block that is not on the screen has no layout: then its start or its end.
fn edge_line_caret(
    layouts: &HashMap<usize, TextLayout>,
    block: usize,
    x: Pixels,
    first: bool,
    blocks: &[Block],
) -> (Caret, bool) {
    let text = blocks[block].text();
    let Some(layout) = layouts.get(&block) else {
        return (Caret::new(block, if first { 0 } else { text.len() }), false);
    };
    let bounds = layout.bounds();
    let half = layout.line_height() / 2.;
    let y = if first {
        bounds.top() + half
    } else {
        bounds.bottom() - half
    };
    let (offset, upstream) = caret_at(layout, point(x, y), text);
    (Caret::new(block, offset), upstream)
}

/// The top of the caret at byte `offset` of the text with `layout`, in window coordinates. At
/// a soft wrap, `upstream` puts it at the end of the upper line, else at the start of the
/// lower line.
fn caret_top(layout: &TextLayout, offset: usize, upstream: bool) -> Point<Pixels> {
    // An empty text has no line, thus no position: the caret is at its start.
    let top = layout
        .position_for_index(offset)
        .unwrap_or_else(|| layout.bounds().origin);
    // The layout gives the end of the upper line.
    if !upstream && wraps_at(layout, offset) {
        point(layout.bounds().left(), top.y + layout.line_height())
    } else {
        top
    }
}

// The text input of macOS: typed text, and later the marked text of accents and other
// languages. The offsets are UTF-16 offsets in the block of the caret.
impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let (_, text) = self.caret_text(cx)?;
        let range = utf16::byte_offset(text, range.start)..utf16::byte_offset(text, range.end);
        *adjusted_range =
            Some(utf16::utf16_offset(text, range.start)..utf16::utf16_offset(text, range.end));
        Some(text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (caret, text) = self.caret_text(cx)?;
        // macOS sees only the block of the caret. A selection over many blocks is the caret.
        let selection = self
            .selection
            .filter(|selection| selection.anchor.block == caret.block)
            .unwrap_or(Selection::caret(caret));
        let (start, end) = selection.ordered();
        let utf16 = |caret: Caret| utf16::utf16_offset(text, caret.offset);
        Some(UTF16Selection {
            range: utf16(start)..utf16(end),
            reversed: selection.head < selection.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.clone()?;
        let (_, text) = self.caret_text(cx)?;
        Some(utf16::utf16_offset(text, marked.start)..utf16::utf16_offset(text, marked.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, false, None, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, true, selected, cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (caret, text) = self.caret_text(cx)?;
        let layout = self.layouts.borrow().get(&caret.block)?.clone();
        let top = caret_top(&layout, utf16::byte_offset(text, range.start), false);
        Some(Bounds::new(top, size(CARET_WIDTH, layout.line_height())))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (caret, text) = self.caret_text(cx)?;
        let layout = self.layouts.borrow().get(&caret.block)?.clone();
        Some(utf16::utf16_offset(text, offset_at(&layout, point, text)))
    }
}
