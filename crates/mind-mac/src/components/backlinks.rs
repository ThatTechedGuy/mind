//! What: This file is responsible for the list of the pages that link to a page. It has a header
//! with their count, and when it is open, a row for each page.
//! Why: as in Notion, the backlinks show where a page is used. The list is closed at first, thus it
//! takes one small line of the page.
//! How: a component that gets the pages and the callbacks. The rows are a list that draws only the
//! rows on the screen and scrolls after `BACKLINKS_ROWS` rows, because a page can have thousands of
//! backlinks. The header has the id "backlinks", and each row has the id `("backlink", index)`.

use std::{ops::Range, rc::Rc};

use gpui_kit::{App, TestSupportExt as _, Window, div, prelude::*, uniform_list};
use mind_core::Page;

use crate::{
    components::{
        OnClick, OnPick, chevron::chevron, controls::ControlStates as _, page_row::page_icon,
        shown_title,
    },
    theme::{
        BACKLINKS_ROWS, CONTROL_HEIGHT, LINE_UI, RADIUS_SMALL, ROW_HEIGHT, SPACE_XS, TEXT_UI,
        Theme, WEIGHT_REGULAR,
    },
};

/// The backlinks of a page.
#[derive(IntoElement)]
pub struct Backlinks {
    /// The pages that link to the page. There is at least one.
    pub pages: Rc<[Page]>,
    /// Whether the rows show.
    pub open: bool,
    /// Opens or closes the list.
    pub on_toggle: OnClick,
    /// Opens a page.
    pub on_open: OnPick<Page>,
}

impl RenderOnce for Backlinks {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let (pages, on_toggle, on_open) = (self.pages, self.on_toggle, self.on_open);
        let count = pages.len();
        let label = match count {
            1 => "1 backlink".to_owned(),
            count => format!("{count} backlinks"),
        };
        let header = div()
            .id("backlinks")
            .h(CONTROL_HEIGHT)
            .pr(SPACE_XS)
            .flex()
            .items_center()
            .gap(SPACE_XS)
            .rounded(RADIUS_SMALL)
            .text_color(palette.content_secondary)
            .control_states(palette)
            .on_click(move |_, window, cx| on_toggle(window, cx))
            .child(chevron("backlinks-chevron", self.open, palette))
            .child(label.clone())
            .test_support()
            .aria_label(label)
            .aria_expanded(self.open);
        let rows = self.open.then(|| {
            uniform_list("backlink-rows", count, move |range: Range<usize>, _, _| {
                let row = |index: usize| {
                    let (page, on_open) = (pages[index].clone(), on_open.clone());
                    let title = shown_title(page.title()).to_owned();
                    div()
                        .id(("backlink", index as u64))
                        .w_full()
                        .h(ROW_HEIGHT)
                        .px(SPACE_XS)
                        .flex()
                        .items_center()
                        .gap(SPACE_XS)
                        .rounded(RADIUS_SMALL)
                        .text_color(palette.content_secondary)
                        .control_states(palette)
                        .child(page_icon(&page, ("backlink-icon", index as u64)))
                        .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                        .on_click(move |_, window, cx| on_open(page.clone(), window, cx))
                        .test_support()
                        .aria_label(title)
                };
                range.map(row).collect()
            })
            .w_full()
            .h(ROW_HEIGHT * count.min(BACKLINKS_ROWS) as f32)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_start()
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .child(header)
            .children(rows)
    }
}
