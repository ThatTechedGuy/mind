//! What: the view of an open note: its title, then its paragraphs, in one column that scrolls.
//! Why: a note can have 10,000 paragraphs, and the window must still draw at 120 fps. Thus
//! the view must not lay out or draw the paragraphs that are not on the screen.
//! How: a GPUI `list`. It asks this view for an item only when that item comes on the screen,
//! keeps the height of each item that it measured, and keeps the shaped text from one frame to
//! the next. Item 0 is the title, thus the title scrolls with the text, as in Notion. Each
//! other item is one block of the document.
//!
//! The list gives each block that it did not measure an estimated height, thus the scrollbar
//! shows the full note. But the list forgets the estimates when its width changes, also at the
//! first frame. Then a block that it did not measure has no height: the scrollbar shows only
//! the measured blocks, and a fast scroll stops at the last of them. Thus, after each width
//! change, the view gives the estimates back. To measure all the blocks one time is not a fix:
//! for 10,000 blocks, it takes one frame of about half a second when the note opens.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Context, ListAlignment, ListState, Pixels, TestSupportExt as _, Window,
    canvas, component::scroll::Scrollbar, div, list, prelude::*, px,
};
use mind_core::Page;
use mind_editor::Document;

use crate::theme::{
    BLOCK_GAP, BLOCK_PADDING_X, BLOCK_PADDING_Y, LINE_BODY, LINE_TITLE, PAGE_MIN_SIDE_PADDING,
    PAGE_TEXT_WIDTH, PAGE_TITLE_TOP, TEXT_BODY, TEXT_TITLE, Theme, WEIGHT_BOLD, WEIGHT_REGULAR,
};

/// The height that the list gives a block before it measures it: one line of text with the
/// padding and the gap. With it, the scrollbar has a good size from the first frame. The list
/// puts the real height in its place when the block comes on the screen.
const BLOCK_HEIGHT_ESTIMATE: Pixels = px(24. + 2. * 3. + 2.);

/// The height above and below the screen that the list also lays out. Then a block is ready
/// before it scrolls on, and a fast scroll shows no empty space.
const OVERDRAW: Pixels = px(400.);

/// The space between the title and the first block.
const TITLE_GAP: Pixels = px(12.);

/// The space after the last block, thus it does not touch the bottom of the window.
const BOTTOM_SPACE: Pixels = px(96.);

/// The view of one open note. The page view makes a new one for each note that opens.
pub struct EditorView {
    /// The id and the title of the note.
    page: Page,
    /// The text of the note.
    document: Document,
    /// The scroll position and the measured heights of the items. The list and the scrollbar
    /// share it.
    list: ListState,
    /// The width of the list when the view last gave it the estimated heights. The list
    /// forgets them when its width changes.
    estimates_width: Rc<Cell<Option<Pixels>>>,
}

impl EditorView {
    /// Makes the view of `page`, with the text in `document`.
    pub fn new(page: Page, document: Document) -> Self {
        // One item for the title, and one for each block.
        let list = ListState::new(document.blocks().len() + 1, ListAlignment::Top, OVERDRAW)
            .with_uniform_item_height(BLOCK_HEIGHT_ESTIMATE);
        Self {
            page,
            document,
            list,
            estimates_width: Rc::default(),
        }
    }

    /// Gives the estimated heights back to the list when its width changed since the last
    /// time. It runs in each frame, after the list laid out its items.
    fn keep_estimates(
        list: &ListState,
        estimates_width: &Cell<Option<Pixels>>,
        window: &mut Window,
    ) {
        let width = list.viewport_bounds().size.width;
        if estimates_width.replace(Some(width)) == Some(width) {
            return;
        }
        // The list forgot all its heights at the new width, thus nothing more is lost. The
        // reset also moves the list to the top, thus the view puts it back.
        let top = list.logical_scroll_top();
        list.reset_with_uniform_height(list.item_count(), BLOCK_HEIGHT_ESTIMATE);
        list.scroll_to(top);
        // After a reset, the list ignores the scroll wheel until it lays out again, and an
        // idle window does not lay out. This frame is already drawing, thus a refresh now does
        // nothing: the view asks for one more frame.
        window.on_next_frame(|window, _| window.refresh());
    }

    /// Makes item `index` of the list. The list calls it only for the items on the screen.
    fn item(&self, index: usize, cx: &App) -> AnyElement {
        let palette = Theme::global(cx).palette();
        // The item fills the width of the list, and its content is in the centre, as wide as
        // the text column. `min_w_0` lets a long word wrap and not make the column wider.
        let column = div().flex_1().min_w_0().max_w(PAGE_TEXT_WIDTH);
        let content = match index.checked_sub(1) {
            None => {
                let title = self.page.title();
                column
                    .id("page-title")
                    .pb(TITLE_GAP)
                    .px(BLOCK_PADDING_X)
                    .text_size(TEXT_TITLE)
                    .line_height(LINE_TITLE)
                    .font_weight(WEIGHT_BOLD)
                    // As in Notion, a note with no title shows "Untitled" in a pale colour.
                    .when(title.is_empty(), |this| {
                        this.text_color(palette.content_tertiary)
                    })
                    .child(match title {
                        "" => "Untitled".to_owned(),
                        title => title.to_owned(),
                    })
                    .test_support()
                    // The tests read the title from the label. An empty label means no title.
                    .aria_label(title.to_owned())
                    .into_any_element()
            }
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
            .when(index == last, |this| this.pb(BOTTOM_SPACE))
            .child(content)
            .into_any_element()
    }
}

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("editor")
            .relative()
            .size_full()
            // The text style of the blocks. The items inherit it.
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
                let estimates_width = self.estimates_width.clone();
                canvas(
                    move |_, window, _| Self::keep_estimates(&list, &estimates_width, window),
                    |_, (), _, _| {},
                )
                .absolute()
                .size_0()
            })
            // As the scrollbars of macOS, it shows while the page scrolls.
            .child(Scrollbar::vertical(&self.list))
            .test_support()
    }
}
