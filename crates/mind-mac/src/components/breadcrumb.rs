//! What: This file is responsible for the path of a page in a bar, such as "Home / Garden / Seeds".
//! The last part is the page that shows.
//! Why: as in Notion, the user sees where the page is in the tree, and goes to a page above it with
//! one click.
//! How: a row made from the path and from the room that the bar has for it. When the parts do not
//! fit, or when there are more than `MOST_PARTS`, a `…` button takes the place of the middle ones.
//! Its menu has the hidden pages, from the top level down, thus each page of the path stays in
//! reach. A narrow bar also hides the first page. A long title is cut: the pages above get at most
//! `CRUMB_MAX_WIDTH`, and the page that shows gets the rest. No part has an icon, because the owner
//! wants the icon of a page only in the sidebar. The count of the parts comes from the room and not
//! from the text, thus a deep path costs the same in a frame as a short one.

use std::{ops::Range, rc::Rc};

use gpui_kit::{
    AnyElement, App, Div, Pixels, Role, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        menu::PopupMenuItem,
    },
    div,
    prelude::*,
    px,
};
use mind_core::{Page, PageId};

use crate::{
    components::{
        OnPick,
        controls::ControlStates as _,
        page_filters,
        popup_side::{Align, dropdown},
        shown_title,
    },
    theme::{
        CRUMB_MAX_WIDTH, CRUMB_MIN_WIDTH, CRUMB_MORE_WIDTH, CRUMB_SEPARATOR_WIDTH, Palette,
        RADIUS_SMALL, SPACE_2XS, SPACE_XS, Theme,
    },
};

/// The most parts that show at once. In a longer path, `…` is one of them.
const MOST_PARTS: usize = 4;

/// The path of a page.
#[derive(IntoElement)]
pub struct Breadcrumb {
    /// The pages of the path, from the top level to the page that shows.
    pub path: Rc<[Page]>,
    /// The width that the bar has for the path.
    pub room: Pixels,
    /// Opens a page above the page that shows.
    pub on_open: OnPick<PageId>,
}

impl RenderOnce for Breadcrumb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let more = theme.to_px(CRUMB_MORE_WIDTH);
        let hidden = hidden_parts(
            self.path.len(),
            self.room,
            theme.to_px(CRUMB_MIN_WIDTH),
            more,
        );
        // An equal share of the room at most, thus the page that shows always has a share too.
        let above = self.path.len().saturating_sub(1);
        let free = match hidden.is_empty() {
            true => self.room,
            false => self.room - more,
        };
        let shares = (above + 1 - hidden.len()) as f32;
        let widest = (free / shares - theme.to_px(CRUMB_SEPARATOR_WIDTH))
            .clamp(px(0.), theme.to_px(CRUMB_MAX_WIDTH));
        let page_above = |index: usize| {
            let page = &self.path[index];
            let (id, on_open) = (page.id(), self.on_open.clone());
            let title = shown_title(page.title()).to_owned();
            let part = part(title.clone())
                .id(("crumb", index))
                .flex_none()
                .max_w(widest)
                .rounded(RADIUS_SMALL)
                .control_states(palette)
                .on_click(move |_, window, cx| on_open(id, window, cx))
                .test_support()
                .role(Role::Button)
                .aria_label(title);
            [part.into_any_element(), separator(palette)]
        };
        div()
            .id("breadcrumb")
            .min_w_0()
            .max_w(self.room)
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(SPACE_2XS)
            .text_color(palette.content_secondary)
            .children((0..hidden.start).flat_map(page_above))
            .when(!hidden.is_empty(), |row| {
                row.child(self.hidden_menu(hidden.clone()))
                    .child(separator(palette))
            })
            .children((hidden.end..above).flat_map(page_above))
            .children(self.path.last().map(|page| {
                let title = shown_title(page.title()).to_owned();
                part(title.clone())
                    .id("header-title")
                    .min_w_0()
                    .text_color(palette.content_primary)
                    .test_support()
                    .aria_label(title)
            }))
            .test_support()
    }
}

impl Breadcrumb {
    /// The `…` button, and its menu of the pages `hidden`.
    fn hidden_menu(&self, hidden: Range<usize>) -> impl IntoElement + use<> {
        let (path, on_open) = (self.path.clone(), self.on_open.clone());
        let button = Button::new("crumb-more")
            .ghost()
            .small()
            .icon(IconName::Ellipsis)
            .tooltip("Show the pages between");
        dropdown("crumb-more", button, Align::Left, move |menu, _, cx| {
            hidden
                .clone()
                .fold(page_filters::menu(menu, cx), |menu, index| {
                    let (page, on_open) = (&path[index], on_open.clone());
                    let id = page.id();
                    menu.item(
                        PopupMenuItem::new(shown_title(page.title()).to_owned())
                            .on_click(move |_, window, cx| on_open(id, window, cx)),
                    )
                })
        })
        .flex_none()
    }
}

/// The title of a page in a box. The title is cut when it does not fit.
fn part(title: String) -> Div {
    div().px(SPACE_XS).py(SPACE_2XS).truncate().child(title)
}

/// The `/` between two parts.
fn separator(palette: &Palette) -> AnyElement {
    div()
        .flex_none()
        .text_color(palette.content_tertiary)
        .child("/")
        .into_any_element()
}

/// The parts of a path of `count` pages that `…` hides in `room`. A part needs the width `part`,
/// and the `…` needs `more`. The page that shows is never hidden.
fn hidden_parts(count: usize, room: Pixels, part: Pixels, more: Pixels) -> Range<usize> {
    // A cast of a negative number gives 0.
    let fit = |room: Pixels| (room / part) as usize;
    if count <= 1 || count <= fit(room).min(MOST_PARTS) {
        return 0..0;
    }
    let shown = fit(room - more).clamp(1, MOST_PARTS - 1);
    // With room for two parts or more, the first one is the page at the top level.
    let first = usize::from(shown > 1);
    first..count - (shown - first)
}
