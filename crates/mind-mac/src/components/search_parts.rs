//! What: This file is responsible for the parts of the search window. They are the search field,
//! the row of filters, one item of the list, and the preview of the selected page.
//! Why: these parts only draw what the search window gives, thus they stay out of it. The
//! window keeps the query, the rows, the selection, and the keys.
//! How: components and functions with props. Each click and each pointer move calls a callback
//! of the window. A filter that is set shows its value in blue, as in Notion.

use crate::theme::{SEARCH_FIELD_HEIGHT, SEARCH_PREVIEW_SHARE, SEARCH_TITLE_SHARE};
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, TestSupportExt as _, Window,
    assets::IconName,
    base::input::InputState,
    component::{
        Sizable as _,
        button::{Button, ButtonRounded, ButtonVariants as _},
        menu::PopupMenu,
    },
    div,
    prelude::*,
    relative,
};
use mind_core::{DateChoice, PageOrder};

use crate::{
    components::{
        OnClick, OnPick,
        controls::section_header,
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{
        BORDER, LINE_UI, Palette, RADIUS_FULL, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_L, SPACE_XL,
        TEXT_BODY, TEXT_PREVIEW_TITLE, TEXT_SMALL, Theme, WEIGHT_BOLD,
    },
};

/// The search field with its icon.
#[derive(IntoElement)]
pub struct SearchField {
    /// The input of the search text.
    pub input: Entity<InputState>,
}

impl RenderOnce for SearchField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .flex_none()
            .h(SEARCH_FIELD_HEIGHT)
            .px(SPACE_L)
            .flex()
            .items_center()
            .gap(SPACE)
            .text_size(TEXT_BODY)
            .child(
                div()
                    .flex_none()
                    .text_color(palette.content_tertiary)
                    .child(IconName::Search),
            )
            .child(
                div()
                    .id("search-field")
                    .flex_1()
                    .min_w_0()
                    .child(self.input)
                    .test_support(),
            )
    }
}

/// The row of filters under the field: Sort and Date.
#[derive(IntoElement)]
pub struct SearchFilters {
    /// The order of the list.
    pub order: PageOrder,
    /// The choice of the Date filter.
    pub date: Option<DateChoice>,
    /// Picks an order in Sort.
    pub on_sort: OnPick<PageOrder>,
    /// Picks or clears a choice of the Date filter.
    pub on_date: OnPick<Option<DateChoice>>,
}

impl RenderOnce for SearchFilters {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *Theme::global(cx);
        let palette = theme.palette();
        // The search counts Best match as no pick.
        let sort_label = page_filters::sort_button_label(
            (self.order != PageOrder::BestMatch).then_some(self.order),
        );
        let date_label = self.date.map_or("Date".to_owned(), |date| {
            format!("Date: {}", page_filters::date_label(date))
        });
        let (order, on_sort) = (self.order, self.on_sort);
        let sort_menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            page_filters::sort_items(page_filters::menu(menu, cx), order, &on_sort)
        };
        let (date, on_date) = (self.date, self.on_date);
        let date_menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            page_filters::date_items(page_filters::menu(menu, cx), date, &on_date)
        };
        div()
            .flex_none()
            // The filters are boxes, thus their edges line up with the edges of the rows below.
            .px(SPACE)
            .pb(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .child(dropdown(
                "filter-sort",
                filter("filter-sort", IconName::ArrowUpDown, sort_label, theme)
                    .when(order != PageOrder::BestMatch, |button| {
                        button.text_color(palette.accent)
                    }),
                Align::Left,
                sort_menu,
            ))
            .child(dropdown(
                "filter-date",
                filter("filter-date", IconName::Calendar, date_label, theme)
                    .when(date.is_some(), |button| button.text_color(palette.accent)),
                Align::Left,
                date_menu,
            ))
    }
}

/// The name of a group of rows, such as "Today".
pub fn group_header(name: &'static str, palette: &Palette) -> AnyElement {
    section_header(name, palette).pt(SPACE).into_any_element()
}

/// One item of the list that a click opens: "New page" or a page.
pub struct SearchItem {
    /// The index of the item in the list. The element id is `search-item` and this index.
    pub index: usize,
    /// The icon in front of the title.
    pub icon: IconName,
    /// The title, with the letters of the search in bold.
    pub title: AnyElement,
    /// The line of the page that matches, for a match in the text, with its words in bold.
    pub line: Option<AnyElement>,
    /// The label that the tests read.
    pub label: String,
    /// The text of `line`, for VoiceOver and the tests.
    pub description: Option<String>,
    /// `true` for the selected item.
    pub selected: bool,
    /// Selects the item. A move of the pointer calls it.
    pub on_hover: OnClick,
    /// Opens the item.
    pub on_open: OnClick,
}

/// The element of `item`. A move of the pointer selects it. A scroll under a still pointer does
/// not, thus the keys keep their selection.
pub fn search_item(item: SearchItem, palette: &Palette) -> AnyElement {
    let (on_hover, on_open) = (item.on_hover, item.on_open);
    div()
        .id(("search-item", item.index as u64))
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .cursor_pointer()
        .when(item.selected, |this| this.bg(palette.bg_hover))
        .on_mouse_move(move |_, window, cx| on_hover(window, cx))
        .on_click(move |_, window, cx| on_open(window, cx))
        .child(
            div()
                .flex_none()
                .text_size(TEXT_BODY)
                .text_color(palette.content_secondary)
                .child(item.icon),
        )
        .map(|this| match item.line {
            None => this.child(div().flex_1().min_w_0().truncate().child(item.title)),
            // All the rows of the list have one height, thus the line is next to the title.
            Some(line) => this
                .child(
                    div()
                        .flex_none()
                        .max_w(relative(SEARCH_TITLE_SHARE))
                        .truncate()
                        .child(item.title),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(TEXT_SMALL)
                        .text_color(palette.content_tertiary)
                        .child(line),
                ),
        })
        .test_support()
        // The tests read the title of a row from its label.
        .aria_label(item.label)
        .when_some(item.description, |this, line| this.aria_description(line))
        .into_any_element()
}

/// The preview of the selected page on the right: its title and its first paragraphs. With no
/// selected page, it is an empty pane.
#[derive(IntoElement)]
pub struct SearchPreview {
    /// The title of the page, and its first paragraphs, or `None` for an empty pane. An empty
    /// title shows "Untitled".
    pub page: Option<(String, Rc<[String]>)>,
}

impl RenderOnce for SearchPreview {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let fonts = theme.fonts();
        let pane = div()
            .id("search-preview")
            .flex_none()
            .w(relative(SEARCH_PREVIEW_SHARE))
            .h_full()
            .overflow_hidden()
            .px(SPACE_XL)
            .pt(SPACE_XL)
            .flex()
            .flex_col()
            .gap(SPACE)
            .bg(palette.bg_chrome)
            .border_l(BORDER)
            .border_color(palette.divider);
        let Some((title, lines)) = self.page else {
            return pane.into_any_element();
        };
        let untitled = title.is_empty();
        let title = super::shown_title(&title).to_owned();
        pane.child(
            div()
                .pb(SPACE)
                .font_family(fonts.heading)
                .text_size(TEXT_PREVIEW_TITLE)
                .font_weight(WEIGHT_BOLD)
                .text_color(if untitled {
                    palette.content_tertiary
                } else {
                    palette.content_primary
                })
                .child(title.clone()),
        )
        .children(lines.iter().map(|line| {
            div()
                // A line keeps the height of its wrapped text. Without `flex_none`, the column
                // makes the lines shorter to fit, and they draw over each other.
                .flex_none()
                .min_h(LINE_UI)
                .font_family(fonts.body)
                .text_size(TEXT_SMALL)
                .line_height(LINE_UI)
                .text_color(palette.content_secondary)
                .child(line.clone())
        }))
        .test_support()
        .aria_label(title)
        .into_any_element()
    }
}

/// A filter button: an icon, the label, and a ▾.
fn filter(id: &'static str, icon: IconName, label: String, theme: Theme) -> Button {
    let palette = theme.palette();
    Button::new(id)
        .ghost()
        .small()
        .rounded(ButtonRounded::Size(theme.to_px(RADIUS_FULL)))
        .border(BORDER)
        .border_color(palette.border_primary)
        .icon(icon)
        .label(label)
        .dropdown_caret(true)
}
