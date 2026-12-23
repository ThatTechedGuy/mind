//! What: This file is responsible for the view of an open note. The view has the title, then the
//! paragraphs, in one column that scrolls.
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
//! paragraph. A selection from a cell of a table to another cell of it is a range of cells:
//! `table_cells` copies, pastes, and clears it as text with tabs. ⌘Z and ⇧⌘Z use the undo
//! history of the note. The keys of the GPUI Kit text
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
//! its depth, and the caret goes past a divider, which has no text. A closed toggle hides its
//! children: the list has an item only for each block that shows, and `rows` changes the index
//! of a block into its item. The caret goes past the hidden blocks.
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
//! Esc selects the block of the caret, and a drag in the page margin selects blocks, as in
//! Notion. ⇧↑ and ⇧↓ then select more blocks, ⇧⌘↑ and ⇧⌘↓ move them, and Tab, ⇧Tab,
//! Backspace, Turn into, and a drag of a handle change all of them.
//!
//! A code block holds lines of code in one block. Enter adds a line break in it, and its text
//! has the colours of its language.
//!
//! `artifact` switches an HTML artifact between its code and its page, and keeps the web views of
//! the pages on the screen. `full_view` shows an artifact in all of the window. `block_drag` moves
//! a block by its handle, `block_select` selects whole blocks, `block_view` draws one block,
//! `caret` draws the caret, `caret_moves` moves the caret, `code_block` colours code, `code_parts`
//! draws the text of a code block in parts of lines, `editing` does the edits, `fill_menu` gives a
//! callout or cells a fill, `find` is ⌘F, `page_link` is the menu of "[[" and opens a clicked link to
//! a page, `format` does the style keys, such as ⌘B, `format_bar` shows the format
//! toolbar over the selected text, `handle_menu` is the menu of the block handle, `image` adds
//! pictures and sets their width, `link` is the link field and opens a clicked link, `items` draws
//! each item of the list, `keys` sends the keys to their methods, `kinds` holds the look of each
//! kind of block, `nesting` does Tab and ⇧Tab, `render` draws the view, `resize` sets the size of a
//! picture or a page with a drag of its edge, `rows` holds the blocks that show, `slash` is the
//! slash menu, `table_cells` does the keys on a range of cells, `table_hover` keeps the table under
//! the pointer, `table_keys` moves in a table, `table_menu` opens the table menu and does its
//! actions, `table_row` draws the cells of a row of a table and its controls, `tabs` picks, adds,
//! renames, and deletes the tabs of a tabs block, `list_heights` keeps the heights of the items,
//! `text_layout` asks the layout of a block where a caret is, `text_runs` gives the text of a block
//! its styles, such as bold, `toggles` opens and closes a toggle, and `input` is the text input of
//! macOS. Typed text gets the style of the character before it, but not its link.

mod artifact;
mod block_drag;
mod block_select;
mod block_view;
mod caret;
mod caret_moves;
mod code_block;
mod code_parts;
mod editing;
mod fill_menu;
mod find;
mod format;
mod format_bar;
mod full_view;
mod handle_menu;
mod image;
mod input;
mod items;
mod keys;
mod kinds;
mod link;
mod list_heights;
mod nesting;
mod page_link;
mod render;
mod resize;
mod rows;
mod slash;
mod table_cells;
mod table_drag;
mod table_hover;
mod table_keys;
mod table_menu;
mod table_row;
mod table_scroll;
mod table_widths;
mod tabs;
mod text_layout;
mod text_runs;
mod toggles;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    rc::Rc,
};

use gpui_kit::{
    AnyElement, AnyView, App, Bounds, ClipboardEntry, ClipboardItem, Context, ElementInputHandler,
    Entity, EventEmitter, FocusHandle, KeyContext, ListAlignment, ListOffset, ListState,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Rems, Rgba, SharedString,
    Subscription, TestSupportExt as _, Window,
    base::{
        actions::{SelectDown, SelectLeft, SelectRight, SelectUp},
        input::{
            Backspace, Copy, Cut, Delete, Enter, Escape, IndentInline, InputEvent, MoveDown,
            MoveEnd, MoveHome, MoveLeft, MoveRight, MoveToEnd, MoveToNextWord, MoveToPreviousWord,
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
use mind_core::{Page, PageId};
use mind_editor::{
    BlockId, BlockKind, BlockSelection, Caret, Document, InlineStyle, Op, Selection, Spans,
    block_keys, shortcut, table::CellRange, utf16,
};

use text_layout::{caret_at, caret_top, edge_line_caret};

use crate::{
    app::commands::{BLOCK_SELECTION_CONTEXT, FULL_VIEW_CONTEXT, MoveBlocksDown, MoveBlocksUp},
    components::{UNTITLED, scroll_fades::scroll_fades},
    containers::backlinks::{Backlinks, OpenPage},
    services::{
        library::Library,
        note::{Edited, Note},
        pictures::Pictures,
    },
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
pub const INPUT_CONTEXT: &str = "Input";

/// The event of a change of the title text: the new title.
#[derive(Debug, Clone)]
pub struct TitleEdited(pub String);

/// The event of a pick of "Database" in the slash menu. The tabs view makes the database inside the
/// note and opens it, because the editor knows only the text of its note.
#[derive(Debug, Clone, Copy)]
pub struct MakeDatabase;

/// The view of one open note. The tabs view makes a new one for each note that opens.
pub struct EditorView {
    /// The title of the note, as the user edits it.
    title: Entity<TextareaState>,
    /// The part between the title and the text, with its keyboard focus: the fields of a row of a
    /// database.
    under_title: Option<(AnyView, FocusHandle)>,
    /// The text of the note. All the views of the note share it.
    note: Entity<Note>,
    /// The id of the note.
    page: PageId,
    /// The notes of the app, for the links to them.
    library: Entity<Library>,
    /// The notes that link to this one, under the title. `None` in a preview.
    backlinks: Option<Entity<Backlinks>>,
    /// The selected text, when the user clicked in the text. Its head is the caret, where
    /// typed text goes.
    selection: Option<Selection>,
    /// The byte range of the marked text in the block of the caret: the text that the input
    /// method of macOS still composes.
    marked: Option<Range<usize>>,
    /// The style of the text that the user types next, after a style key with no selection.
    /// `None` when typed text gets the style of the character before it.
    typed_style: Option<InlineStyle>,
    /// At a soft wrap, true when the caret is at the end of the upper line, not at the start
    /// of the lower line.
    upstream: bool,
    /// The slash menu, while it is open.
    slash: Option<slash::Slash>,
    /// The menu of the pages after a typed "[[", while it is open.
    link_menu: Option<page_link::LinkMenu>,
    /// The find bar of ⌘F, while it is open.
    find: Option<find::Find>,
    /// The match of ⌘F to scroll onto the screen.
    scroll_to: find::ScrollTo,
    /// The format toolbar over the selected text.
    format_bar: format_bar::FormatBar,
    /// The link field, and the link under the mouse.
    links: link::Links,
    /// The menu of the block handle, while it is open.
    block_menu: Option<handle_menu::BlockMenu>,
    /// The fill menu of a callout or of cells, while it is open.
    fill_menu: Option<fill_menu::FillMenu>,
    /// The rename of a tab, while the input of its name is open.
    tab_rename: Option<tabs::TabRename>,
    /// The pictures of the notes, which all the views share.
    pictures: Entity<Pictures>,
    /// The drag of the edge of a picture, of the page of an artifact, or of a column of a table,
    /// while it goes on.
    block_resize: Option<resize::BlockResize>,
    /// The web views of the pages of the artifacts, and the artifact that fills the window.
    artifacts: artifact::Artifacts,
    /// The drag of a block handle, while it goes on.
    block_drag: Option<block_drag::BlockDrag>,
    /// The selected whole blocks. While it is set, the view has no caret.
    block_selection: Option<BlockSelection>,
    /// The indexes of the selected blocks with their children, for the items of this frame.
    /// The render finds them one time, thus each item does not walk the selection again.
    selected_blocks: Option<Range<usize>>,
    /// The range of cells of a table that the selection holds, for the items of this frame. The
    /// render finds it one time, thus each row of the table does not find it again.
    selected_cells: Option<CellRange>,
    /// The block where a drag in the page margin started, and the y of the pointer, while the
    /// button is down.
    margin_drag: Option<(usize, Pixels)>,
    /// The x of the caret when ↑ or ↓ started. The next ↑ or ↓ goes to it, thus the caret
    /// keeps its column over a short line.
    goal_x: Option<Pixels>,
    /// The keyboard focus of the text.
    focus: FocusHandle,
    /// The text layout of each block in the last frame, by the index of the block. It gives
    /// the caret for a click, and the place of the caret.
    layouts: Rc<RefCell<HashMap<usize, text_layout::BlockLayout>>>,
    /// The place of the caret in this frame, which the row of the caret puts in it when it
    /// lays out, or `None` when no row drew the caret.
    caret_place: text_layout::PlaceCell,
    /// The number of each numbered item, by the index of the block, from
    /// `Document::list_numbers`. `None` until the next frame that draws a numbered item, after
    /// an edit that can change them.
    numbers: RefCell<Option<Vec<usize>>>,
    /// The colours of each code block, by its id. A frame scans a code block again only when
    /// its text or its language changed.
    code: RefCell<HashMap<BlockId, Rc<code_block::CodeColours>>>,
    /// The inline code colours and the description of the styles of each styled block, by its
    /// id. A frame builds them again only when the text or the styles of the block changed.
    styles: RefCell<HashMap<BlockId, Rc<code_block::BlockStyles>>>,
    /// The view of each block that was on the screen, by its id. A key press notifies only the
    /// view of the block that it changed, thus GPUI draws the other rows from the last frame.
    rows: RefCell<HashMap<BlockId, Entity<block_view::BlockView>>>,
    /// The blocks that show, one for each item of the list after the title. A closed toggle
    /// hides its children.
    shown: RefCell<rows::Rows>,
    /// The items whose text changed since the last frame, or since the last op that adds or
    /// removes rows. The list measures them again in one call: each call builds the tree of
    /// all the items again, thus a paste into 1,000 cells must not make 1,000 calls.
    typed_items: Cell<Option<Range<usize>>>,
    /// The table of the last row of a table that this frame drew. The next rows of the same
    /// table use it, thus they do not walk back to the table block.
    table_of_rows: Cell<Option<table_row::TableOfRows>>,
    /// The table under the pointer, which shows its handles and its `+` bars.
    table_hover: Option<table_hover::TableHover>,
    /// The drag of a row, a column, or the corner of a table, while it goes on.
    table_drag: Option<table_drag::TableDrag>,
    /// The horizontal scroll of each table that was wider than the page, by the id of the table.
    table_scroll: HashMap<BlockId, Pixels>,
    /// The scroll position and the measured heights of the items. The list and the scrollbar
    /// share it.
    list: ListState,
    /// The top of the list in this frame: its first item, and the place of the top in it. A
    /// code block draws its parts from the window height that the top is in.
    top: ListOffset,
    /// The width of the list in the last frame. The room of a table on the page comes from it.
    list_width: Pixels,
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
    /// The listener for the pictures that finished their load.
    _picture_loads: Subscription,
    /// The listeners for the backlinks, and for the notes that a link shows as gone.
    _links: [Subscription; 2],
}

impl EditorView {
    /// Makes the view of the note `page` with the text in `note`, on the background of
    /// `background`. `library` has the other notes, the pictures, and the maker of the web views.
    pub fn new(
        page: &Page,
        note: Entity<Note>,
        library: Entity<Library>,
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
                .default_value(page.title().to_owned())
        });
        let title_edits = cx.subscribe(&title, |_, title, event, cx| {
            if let InputEvent::Change = event {
                cx.emit(TitleEdited(title.read(cx).value().to_string()));
                // The label of the title item shows the new text.
                cx.notify();
            }
        });
        let note_edits = cx.subscribe(&note, |this, _, edit, cx| this.note_edited(edit, cx));
        // The text goes to the database at once when the view closes.
        cx.on_release(|this, cx| this.note.update(cx, |note, cx| note.save_now(cx)))
            .detach();
        let (page, shared) = (page.id(), library.read(cx));
        let (pictures, web_views) = (shared.pictures().clone(), shared.web_views().clone());
        let backlinks = cx.new(|cx| Backlinks::new(library.clone(), page, cx));
        let links = [
            cx.subscribe(&backlinks, |_, _, open: &OpenPage, cx| {
                cx.emit(open.clone())
            }),
            cx.observe(&library, |_, _, cx| cx.notify()),
        ];
        // A picture that loaded draws its row again.
        let picture_loads = cx.observe(&pictures, |_, _, cx| cx.notify());
        // One item for the title, and one for each block that shows.
        let shown = rows::Rows::new(note.read(cx).document());
        let list = ListState::new(shown.len() + 1, ListAlignment::Top, OVERDRAW)
            .with_uniform_item_height(block_height_estimate(window.rem_size()));
        let focus = cx.focus_handle();
        let full_view_focus = Self::close_full_view_on_focus_out(&focus, window, cx);
        Self {
            title,
            under_title: None,
            note,
            page,
            library,
            backlinks: Some(backlinks),
            selection: None,
            marked: None,
            typed_style: None,
            upstream: false,
            slash: None,
            link_menu: None,
            find: None,
            scroll_to: Rc::default(),
            format_bar: format_bar::FormatBar::default(),
            links: link::Links::default(),
            block_menu: None,
            fill_menu: None,
            tab_rename: None,
            pictures,
            block_resize: None,
            artifacts: artifact::Artifacts::new(web_views, full_view_focus),
            block_drag: None,
            block_selection: None,
            selected_blocks: None,
            selected_cells: None,
            margin_drag: None,
            goal_x: None,
            focus,
            layouts: Rc::default(),
            caret_place: Rc::default(),
            numbers: RefCell::default(),
            code: RefCell::default(),
            styles: RefCell::default(),
            rows: RefCell::default(),
            shown: RefCell::new(shown),
            table_of_rows: Cell::default(),
            typed_items: Cell::default(),
            table_hover: None,
            table_drag: None,
            table_scroll: HashMap::new(),
            list,
            top: ListOffset::default(),
            list_width: Pixels::ZERO,
            estimates_for: Rc::default(),
            reveal: Rc::default(),
            background,
            _title_edits: title_edits,
            _note_edits: note_edits,
            _picture_loads: picture_loads,
            _links: links,
        }
    }

    /// Shows `view` between the title and the text. Tab in the title gives the keyboard to `focus`.
    pub fn set_under_title(&mut self, view: AnyView, focus: FocusHandle, cx: &mut Context<Self>) {
        self.under_title = Some((view, focus));
        cx.notify();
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
    /// sidebar. When the input already shows it, the caret and the undo history stay, and the
    /// view does not draw again: each key in the title comes back here from the library.
    pub fn set_title(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.title.update(cx, |input, cx| {
            let changed = input.value() != title;
            if changed {
                input.set_value(title.to_owned(), window, cx);
            }
            changed
        });
        if changed {
            cx.notify();
        }
    }

    /// Scrolls to the title, focuses it, and selects all of it, thus typing replaces it.
    pub fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list.scroll_to_reveal_item(0);
        self.title.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }
}

// Lets the tabs view listen for `TitleEdited` and `OpenPage`.
impl EventEmitter<TitleEdited> for EditorView {}
impl EventEmitter<OpenPage> for EditorView {}

// Lets the tabs view listen for `MakeDatabase`.
impl EventEmitter<MakeDatabase> for EditorView {}
