//! What: the view of an open note: its title, then its paragraphs, in one column that scrolls.
//! Why: a note can have 10,000 paragraphs, and the window must still draw at 120 fps. Thus
//! the view must not lay out or draw the paragraphs that are not on the screen.
//! How: a GPUI `list`. It asks this view for an item only when that item comes on the screen,
//! keeps the height of each item that it measured, and keeps the shaped text from one frame to
//! the next. Item 0 is the title, thus the title scrolls with the text, as in Notion. Each
//! other item is one block of the document.
//!
//! The title is a GPUI Kit text area that grows with its lines, thus a long title wraps and
//! is not cut off. Each change of its text goes out as a `TitleEdited`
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
//!
//! Each block has a kind and a depth. The item draws the marker of its kind and the indent of
//! its depth, and the caret goes past a divider, which has no text.
//!
//! A typed "/" opens the slash menu, which turns the block into another kind. Tab and ⇧Tab
//! change the depth of the block of the caret, with its children. The view counts the numbers
//! of the numbered items one time after an edit, and keeps them for the frames after it.
//!
//! While the pointer is on a block, the block handle shows at its left: `+` adds a block below
//! and opens the slash menu, and the drag handle opens the menu of the block. A drag of the
//! drag handle moves the block with its children: up and down choose the place, and left and
//! right choose the depth.
//!
//! `block_drag` moves a block by its handle, `caret_moves` moves the caret, `editing` does the edits, `handle_menu` is the menu of the
//! block handle, `items` draws each item of the list, `kinds` holds the look of each kind of
//! block, `nesting` does Tab and ⇧Tab, `slash` is the slash menu, `text_layout` asks the layout
//! of a block where a caret is, and `input` is the text input of macOS.

mod block_drag;
mod caret_moves;
mod editing;
mod handle_menu;
mod input;
mod items;
mod kinds;
mod nesting;
mod slash;
mod text_layout;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    rc::Rc,
};

use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, ElementInputHandler, Entity, EventEmitter,
    FocusHandle, HighlightStyle, ListAlignment, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Rems, Rgba, SharedString, StyledText, Subscription,
    TestSupportExt as _, TextLayout, UnderlineStyle, Window,
    base::{
        actions::{SelectDown, SelectLeft, SelectRight, SelectUp},
        input::{
            Backspace, Copy, Cut, Enter, Escape, IndentInline, InputEvent, MoveDown, MoveEnd,
            MoveHome, MoveLeft, MoveRight, MoveToEnd, MoveToNextWord, MoveToPreviousWord,
            MoveToStart, MoveUp, OutdentInline, Paste, Redo, SelectAll, SelectToEnd,
            SelectToEndOfLine, SelectToNextWordEnd, SelectToPreviousWordStart, SelectToStart,
            SelectToStartOfLine, TextareaState, Undo,
        },
    },
    canvas,
    component::scroll::Scrollbar,
    div, fill, list, point,
    prelude::*,
    px, size,
};
use mind_editor::{BlockId, BlockKind, Caret, Document, Op, Selection, shortcut, utf16};

use text_layout::{caret_at, caret_top, edge_line_caret};

use crate::{
    components::{UNTITLED, scroll_fades::scroll_fades},
    services::note::{Edited, Note},
    theme::{
        BLOCK_GAP, BLOCK_PADDING_X, BLOCK_PADDING_Y, BORDER, CARET_WIDTH, LINE_BODY, LINE_TITLE,
        PAGE_MIN_SIDE_PADDING, PAGE_TEXT_WIDTH, PAGE_TITLE_TOP, SPACE_2XL, SPACE_M, TEXT_BODY,
        TEXT_TITLE, Theme, WEIGHT_BOLD, WEIGHT_REGULAR,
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

/// The most lines that the title shows. After that, the title scrolls inside itself.
const TITLE_MAX_LINES: usize = 20;

/// The space between the title and the first block.
const TITLE_GAP: Rems = SPACE_M;

/// The key context of the GPUI Kit text inputs. With it, the view gets the same editing keys.
const INPUT_CONTEXT: &str = "Input";

/// The event of a change of the title text: the new title.
#[derive(Debug, Clone)]
pub struct TitleEdited(pub String);

/// The view of one open note. The tabs view makes a new one for each note that opens.
pub struct EditorView {
    /// The title of the note, as the user edits it.
    title: Entity<TextareaState>,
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
    /// The slash menu, while it is open.
    slash: Option<slash::Slash>,
    /// The menu of the block handle, while it is open.
    block_menu: Option<handle_menu::BlockMenu>,
    /// The drag of a block handle, while it goes on.
    block_drag: Option<block_drag::BlockDrag>,
    /// The x of the caret when ↑ or ↓ started. The next ↑ or ↓ goes to it, thus the caret
    /// keeps its column over a short line.
    goal_x: Option<Pixels>,
    /// The keyboard focus of the text.
    focus: FocusHandle,
    /// The text layout of each block in the last frame, by the index of the block. It gives
    /// the caret for a click, and the place of the caret.
    layouts: Rc<RefCell<HashMap<usize, TextLayout>>>,
    /// The number of each numbered item, by the index of the block, from
    /// `Document::list_numbers`. `None` until the next frame that draws a numbered item, after
    /// an edit that can change them.
    numbers: RefCell<Option<Vec<usize>>>,
    /// The scroll position and the measured heights of the items. The list and the scrollbar
    /// share it.
    list: ListState,
    /// The item to scroll onto the screen after the list lays out the next frame, with the
    /// heights of the blocks that an edit made.
    reveal: Rc<Cell<Option<usize>>>,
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
        // As in Notion, a note with no title shows "Untitled" in a pale colour. A long title
        // wraps, thus the input is a text area that grows with its lines. Enter does not
        // add a line break: the title is one line of text.
        let title = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, TITLE_MAX_LINES)
                .submit_on_enter(true)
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
                this.show_edit(&edit.op, edit.block, cx);
                let document = this.note.read(cx).document();
                let after = |s: Selection| s.after(&edit.op, edit.block, document);
                this.selection = this.selection.map(after);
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
            slash: None,
            block_menu: None,
            block_drag: None,
            goal_x: None,
            focus: cx.focus_handle(),
            layouts: Rc::default(),
            numbers: RefCell::default(),
            list,
            estimates_for: Rc::default(),
            reveal: Rc::default(),
            background,
            _title_edits: title_edits,
            _note_edits: note_edits,
        }
    }

    /// The caret: the head of the selection.
    fn caret(&self) -> Option<Caret> {
        self.selection.map(|selection| selection.head)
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

    /// Scrolls the item in `reveal` onto the screen when it is not all on the screen. It runs
    /// after the list laid out this frame, thus a new block has its height. Before the layout,
    /// it has none, and a new block below the screen stayed below it. GPUI also moves an item
    /// that is already on the screen to the bottom edge, thus the view checks first.
    fn reveal_measured(list: &ListState, reveal: &Cell<Option<usize>>, window: &mut Window) {
        let Some(item) = reveal.take() else {
            return;
        };
        let view = list.viewport_bounds();
        let shown = list
            .bounds_for_item(item)
            .is_some_and(|bounds| bounds.top() >= view.top() && bounds.bottom() <= view.bottom());
        if !shown {
            list.scroll_to_reveal_item(item);
            // This frame is already drawing, thus the next frame shows the new place.
            window.on_next_frame(|window, _| window.refresh());
        }
    }
}

// Lets the tabs view listen for `TitleEdited`.
impl EventEmitter<TitleEdited> for EditorView {}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The menu opens at the "/" in the layout of the last frame.
        let slash_menu = self.slash_menu(window, cx);
        self.drag_scroll(window, cx);
        let drop_line = self.drop_line(window, cx);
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
            // While the slash menu is open, it gets these keys before the text.
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.slash_step(-1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.slash_step(1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                if this.slash_enter(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.slash_escape(cx) {
                    cx.stop_propagation();
                }
            }))
            .map(|this| Self::follow_block_drag(this, cx))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::paste))
            // The title input also sends Tab here. Only the text of the blocks indents.
            .on_action(cx.listener(|this, _: &IndentInline, window, cx| {
                if this.focus.is_focused(window) {
                    this.indent(1, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                if this.focus.is_focused(window) {
                    this.indent(-1, cx);
                }
            }))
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
                this.step(|_, document| Caret::document_start(document), false, cx);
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
                this.step(|_, document| Caret::document_start(document), true, cx);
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
                .size_full(),
            )
            // A canvas lays out after the list, which is before it in the tree, thus here the
            // list has its width of this frame.
            .child({
                let list = self.list.clone();
                let estimates_for = self.estimates_for.clone();
                let reveal = self.reveal.clone();
                canvas(
                    move |_, window, _| {
                        Self::keep_estimates(&list, &estimates_for, window);
                        Self::reveal_measured(&list, &reveal, window);
                    },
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
            .children(drop_line)
            .children(slash_menu)
            .children(self.block_menu_view(cx))
            .test_support()
    }
}
