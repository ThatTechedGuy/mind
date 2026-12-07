//! What: the sidebar on the left of the window: the list of notes and the settings row.
//! Why: as in Notion, the sidebar is where the user finds the pages and the settings.
//! How: a view that asks the store for the notes, then shows one row for each note. The list
//! draws only the rows on the screen, thus a list of many notes stays fast.

use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, TestSupportExt as _, Window, assets::IconName, div, prelude::*, px,
    uniform_list,
};
use mind_core::{Page, Store, notes};

use crate::{
    app::actions::OpenSettings,
    theme::{
        RADIUS_SMALL, ROW_HEIGHT, SIDEBAR_WIDTH, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT, Theme,
        WEIGHT_MEDIUM,
    },
};

/// The sidebar.
pub struct Sidebar {
    /// The notes, oldest first. It is empty until the store answers.
    pages: Vec<Page>,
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
        Self { pages: Vec::new() }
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
                div()
                    .id(("page-row", index as u64))
                    // The list does not limit the width of a row, thus the row sets it.
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .test_support()
                    // The tests read the title of a row from its label.
                    .aria_label(title.clone())
                    // `truncate` cuts a long title with "…" and keeps it on one line.
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .into_any_element()
            })
            .collect()
    }
}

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
            .px(px(8.))
            .pb(px(8.))
            .child(
                div()
                    .h(ROW_HEIGHT)
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Pages"),
            )
            .child(
                // `processor` lets the list call `rows` on this view when it draws.
                uniform_list(
                    "pages",
                    self.pages.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| this.rows(range, cx)),
                )
                // The list takes all the free height and scrolls. `min_h_0` lets it be
                // shorter than its rows.
                .flex_1()
                .min_h_0(),
            )
            .child(
                div()
                    .id("open-settings")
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
