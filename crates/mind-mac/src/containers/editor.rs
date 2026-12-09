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
//! The list gives each block that it did not measure an estimated height, thus the scrollbar
//! shows the full note. But the list forgets the estimates when its width changes, also at the
//! first frame. Then a block that it did not measure has no height: the scrollbar shows only
//! the measured blocks, and a fast scroll stops at the last of them. Thus, after each width
//! change, the view gives the estimates back. To measure all the blocks one time is not a fix:
//! for 10,000 blocks, it takes one frame of about half a second when the note opens.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, ListAlignment, ListState, Pixels, Rems, Rgba,
    Subscription, TestSupportExt as _, Window,
    base::input::{InputEvent, InputState},
    canvas,
    component::scroll::Scrollbar,
    div, list,
    prelude::*,
    px,
};
use mind_editor::Document;

use crate::{
    components::{UNTITLED, scroll_fades::scroll_fades},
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

/// The event of a change of the title text: the new title.
#[derive(Debug, Clone)]
pub struct TitleEdited(pub String);

/// The view of one open note. The tabs view makes a new one for each note that opens.
pub struct EditorView {
    /// The title of the note, as the user edits it.
    title: Entity<InputState>,
    /// The text of the note.
    document: Document,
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
}

impl EditorView {
    /// Makes the view of a note with this title and the text in `document`, on the background
    /// that `background` gives.
    pub fn new(
        title: &str,
        document: Document,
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
        // One item for the title, and one for each block.
        let list = ListState::new(document.blocks().len() + 1, ListAlignment::Top, OVERDRAW)
            .with_uniform_item_height(block_height_estimate(window.rem_size()));
        Self {
            title,
            document,
            list,
            estimates_for: Rc::default(),
            background,
            _title_edits: title_edits,
        }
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

    /// Makes item `index` of the list. The list calls it only for the items on the screen.
    fn item(&self, index: usize, cx: &App) -> AnyElement {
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
                let text = self.document.blocks()[block].text().to_owned();
                column
                    .id(("block", block as u64))
                    .py(BLOCK_PADDING_Y)
                    .px(BLOCK_PADDING_X)
                    // An empty paragraph still gets the height of one line.
                    .min_h(LINE_BODY)
                    .child(text.clone())
                    .test_support()
                    .aria_label(text)
                    .into_any_element()
            }
        };
        // The space above the title and the space after the last block are parts of the
        // items, not padding of the list. The list puts its padding inside the window edge, and
        // does not always draw a block that scrolls into it: the top block flickered.
        let last = self.document.blocks().len();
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
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let background = (self.background)(theme);
        let fonts = theme.fonts();
        // The theme can have changed since the last render.
        self.title
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        div()
            .id("editor")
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
                    cx.processor(|this, index: usize, _, cx| this.item(index, cx)),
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
                    |_, (), _, _| {},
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
