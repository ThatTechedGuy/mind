//! What: the sidebar on the left of the window: the "Create page" row, the list of notes, and
//! the settings row. A click on a note opens it.
//! Why: as in Notion, the sidebar is where the user finds and makes the pages, and opens the
//! settings.
//! How: a view that asks the store for the notes, then shows one row for each note. The
//! "Create page" row and the `+` button ask the store for a new note, and the view adds its
//! row when the store answers. The list
//! draws only the rows on the screen, thus a list of many notes stays fast. When the rows do not
//! fit, a scrollbar shows while the pointer is on the list. A line separates the list from the
//! settings row, and the rows fade out above it while more rows are below.

use std::ops::Range;

use gpui_kit::{
    AnyElement, Bounds, Context, EventEmitter, Pixels, ScrollStrategy, TestSupportExt as _,
    UniformListScrollHandle, Window,
    assets::IconName,
    canvas,
    component::scroll::{Scrollbar, ScrollbarMode},
    div, fill, linear_color_stop, linear_gradient, point,
    prelude::*,
    px, size, uniform_list,
};
use mind_core::{Page, PageId, Store, notes};

use crate::{
    app::actions::OpenSettings,
    theme::{
        RADIUS_SMALL, ROW_HEIGHT, SIDEBAR_WIDTH, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT, Theme,
        WEIGHT_MEDIUM,
    },
};

/// The space at each side of the sidebar. The scrollbar is in the space on the right.
const GUTTER: Pixels = px(8.);

/// The event of a click on a note in the list: the main window opens that note.
#[derive(Debug, Clone)]
pub struct OpenPage(pub Page);

/// The sidebar.
pub struct Sidebar {
    /// The store, to make new notes.
    store: Store,
    /// The notes, oldest first. It is empty until the store answers.
    pages: Vec<Page>,
    /// The note of the active tab. Its row has the selected colour.
    open: Option<PageId>,
    /// The scroll position of the list. The list and its scrollbar share it.
    scroll: UniformListScrollHandle,
}

impl Sidebar {
    /// Makes the sidebar and starts to load the notes from `store`.
    pub fn new(store: &Store, cx: &mut Context<Self>) -> Self {
        // The store reads on its own thread. This task only waits for the answer, thus the
        // window shows at once, and the rows come when the notes are ready.
        let pages = notes::list(store);
        cx.spawn(async move |this, cx| match pages.await {
            Ok(pages) => {
                // `update` fails only when the sidebar is gone. Then there is nothing to show.
                let _ = this.update(cx, |sidebar, cx| {
                    sidebar.pages = pages;
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the notes did not load: {error}"),
        })
        // `detach` lets the task run to its end without a handle to keep it.
        .detach();
        Self {
            store: store.clone(),
            pages: Vec::new(),
            open: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    /// Gives the row of the note `id` the selected colour, and takes it from the other rows.
    pub fn select(&mut self, id: Option<PageId>, cx: &mut Context<Self>) {
        self.open = id;
        cx.notify();
    }

    /// Takes the row of the note `id` out of the list, such as when the note went to the Trash.
    pub fn remove(&mut self, id: PageId, cx: &mut Context<Self>) {
        self.pages.retain(|page| page.id() != id);
        if self.open == Some(id) {
            self.open = None;
        }
        cx.notify();
    }

    /// Makes a new note, then adds its row and scrolls the list to it.
    fn create_page(&mut self, cx: &mut Context<Self>) {
        let page = notes::create(&self.store);
        cx.spawn(async move |this, cx| match page.await {
            Ok(page) => {
                let _ = this.update(cx, |sidebar, cx| {
                    // The list is in the order of the ids. A new note has the newest id, thus
                    // it goes at the end, also when two clicks answer in the other order.
                    let index = sidebar.pages.partition_point(|row| row.id() < page.id());
                    sidebar.pages.insert(index, page);
                    // The list moves only when the new row is not on the screen.
                    sidebar
                        .scroll
                        .scroll_to_item(index, ScrollStrategy::Nearest);
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the note was not made: {error}"),
        })
        .detach();
    }

    /// Makes the rows in `range`. The list calls it only for the rows on the screen.
    fn rows(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        let palette = Theme::global(cx).palette();
        self.pages[range.clone()]
            .iter()
            .zip(range)
            .map(|(page, index)| {
                // As in Notion, a note with no title shows "Untitled".
                let title = match page.title() {
                    "" => "Untitled".to_owned(),
                    title => title.to_owned(),
                };
                let selected = self.open == Some(page.id());
                let page = page.clone();
                div()
                    .id(("page-row", index as u64))
                    // The list does not limit the width of a row, thus the row sets it.
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(if selected {
                        palette.content_primary
                    } else {
                        palette.content_secondary
                    })
                    .when(selected, |this| this.bg(palette.sidebar_selected))
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    // The main window opens the note, then selects its row.
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenPage(page.clone()))))
                    .test_support()
                    // The tests read the title of a row from its label.
                    .aria_label(title.clone())
                    // As in Notion, a page with no icon of its own shows the page icon.
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_BODY)
                            .child(IconName::FileText),
                    )
                    // `truncate` cuts a long title with "…" and keeps it on one line.
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .into_any_element()
            })
            .collect()
    }
}

impl Sidebar {
    /// The line and the fade at the bottom of the list. The line always shows. The fade shows
    /// only while more rows are below.
    fn bottom_edge(scroll: &UniformListScrollHandle, cx: &Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // `clone` gives a second handle to the same scroll position, not a copy of the list.
        let scroll = scroll.clone();
        // A canvas draws at each frame with no new render. Thus the check below uses the
        // scroll position of this frame, also while the user scrolls.
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                // `Some(false)` means the rows do not fit and the last row is not on the screen.
                if scroll.is_scrolled_to_end() == Some(false) {
                    // The fade has the sidebar color at the bottom and is clear at the top.
                    // GPUI cannot blur what is behind an element, thus a fade is the nearest
                    // effect.
                    window.paint_quad(fill(
                        bounds,
                        linear_gradient(
                            0.,
                            linear_color_stop(palette.bg_chrome, 0.),
                            linear_color_stop(palette.bg_chrome.alpha(0.), 1.),
                        ),
                    ));
                }
                let line = Bounds::new(
                    point(bounds.left(), bounds.bottom() - px(1.)),
                    size(bounds.size.width, px(1.)),
                );
                window.paint_quad(fill(line, palette.divider));
            },
        )
        // The edge goes across the full sidebar, also into its padding on the left.
        .absolute()
        .bottom_0()
        .left(-GUTTER)
        .right_0()
        .h(px(32.))
    }
}

// Lets the main window listen for `OpenPage`.
impl EventEmitter<OpenPage> for Sidebar {}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("sidebar")
            .flex_none()
            .w(SIDEBAR_WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_chrome)
            .pt(TOP_BAR_HEIGHT)
            .px(GUTTER)
            .pb(px(8.))
            .child(
                div()
                    .id("create-page")
                    // Space between this row and the "Private" header.
                    .mb(px(8.))
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(cx.listener(|sidebar, _, _, cx| sidebar.create_page(cx)))
                    .child(div().text_size(TEXT_BODY).child(IconName::SquarePen))
                    .child("Create page")
                    .test_support(),
            )
            .child(
                div()
                    // As in Notion, the `+` button shows only while the pointer is on this row.
                    .group("private-header")
                    .h(ROW_HEIGHT)
                    .pl(px(8.))
                    .pr(px(4.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Private")
                    .child(
                        div()
                            .id("new-page")
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(RADIUS_SMALL)
                            .text_size(TEXT_BODY)
                            // A clear colour, not `invisible`, keeps the button in its place
                            // and lets it get the click.
                            .text_color(palette.content_secondary.alpha(0.))
                            .cursor_pointer()
                            .group_hover("private-header", |style| {
                                style.text_color(palette.content_secondary)
                            })
                            .hover(|style| {
                                style
                                    .bg(palette.bg_hover)
                                    .text_color(palette.content_primary)
                            })
                            .active(|style| style.bg(palette.bg_pressed))
                            .on_click(cx.listener(|sidebar, _, _, cx| sidebar.create_page(cx)))
                            .child(IconName::Plus)
                            .test_support(),
                    ),
            )
            .child(
                // The box takes all the free height. `min_h_0` lets it be shorter than its rows.
                // `relative` lets the scrollbar sit on top of the list. The box goes into the
                // right padding of the sidebar, thus the scrollbar is at the edge of the
                // sidebar and not on the rows.
                div()
                    .flex_1()
                    .min_h_0()
                    .mr(-GUTTER)
                    .relative()
                    .child(
                        // `processor` lets the list call `rows` on this view when it draws.
                        uniform_list(
                            "pages",
                            self.pages.len(),
                            cx.processor(|this, range: Range<usize>, _, cx| this.rows(range, cx)),
                        )
                        .track_scroll(&self.scroll)
                        .size_full()
                        // Keeps the rows where they were before the box moved right.
                        .pr(GUTTER)
                        // Space after the last row, thus it does not touch the line.
                        .pb(GUTTER),
                    )
                    .child(Self::bottom_edge(&self.scroll, cx))
                    // As in Notion, the scrollbar shows only while the pointer is on the list,
                    // and only when the rows do not fit.
                    .child(
                        Scrollbar::vertical(&self.scroll)
                            .mode(ScrollbarMode::Hover)
                            // The track fills the gutter. The thumb gets wider on hover, but
                            // stays in the gutter.
                            .styles(|styles| {
                                styles
                                    .track(|track| track.width(GUTTER))
                                    .thumb(|thumb| thumb.width(px(4.)).inset(px(2.)))
                                    .thumb_hover(|thumb| thumb.width(px(6.)).inset(px(1.)))
                                    .thumb_active(|thumb| thumb.width(px(6.)).inset(px(1.)))
                            }),
                    ),
            )
            .child(
                div()
                    .id("open-settings")
                    // Space between the line at the bottom of the list and this row.
                    .mt(px(4.))
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
                    // An icon takes the text size of its parent as its size.
                    .child(div().text_size(TEXT_BODY).child(IconName::Settings))
                    .child("Settings")
                    .test_support(),
            )
            // Lets the tests find this element by its id. In the app, it does nothing.
            .test_support()
    }
}
