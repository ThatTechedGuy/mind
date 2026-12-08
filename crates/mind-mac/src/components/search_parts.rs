//! What: the parts of the search window: the search field, the row of filters, one item of the
//! list, and the preview of the selected page.
//! Why: these parts only draw what the search window gives, thus they stay out of it. The
//! window keeps the query, the rows, the selection, and the keys.
//! How: components and functions with props. Each click and each pointer move calls a callback
//! of the window. A filter that is set shows its value in blue, as in Notion.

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
    px, relative,
};
use mind_core::{PageOrder, PersonId};

use crate::{
    components::{
        OnClick, OnPick,
        page_filters::{self, DateChoice},
        popup_side::{Align, dropdown},
    },
    theme::{
        LINE_UI, Palette, RADIUS_FULL, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_L, SPACE_XL,
        TEXT_BODY, TEXT_PREVIEW_TITLE, TEXT_SMALL, Theme, WEIGHT_BOLD, WEIGHT_MEDIUM,
    },
};

/// The height of the search field at the top of the panel.
const FIELD_HEIGHT: gpui_kit::Pixels = px(52.);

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
            .h(FIELD_HEIGHT)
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

/// The row of filters under the field: Sort, Created by, and Date.
#[derive(IntoElement)]
pub struct SearchFilters {
    /// The order of the list.
    pub order: PageOrder,
    /// The person of the Created by filter, with the name that the button shows.
    pub created_by: Option<(PersonId, String)>,
    /// The choice of the Date filter.
    pub date: Option<DateChoice>,
    /// The people of the Created by filter, with the names that the menu shows.
    pub people: Vec<(PersonId, String)>,
    /// Picks an order in Sort.
    pub on_sort: OnPick<PageOrder>,
    /// Picks or clears a person of the Created by filter.
    pub on_created_by: OnPick<Option<PersonId>>,
    /// Picks or clears a choice of the Date filter.
    pub on_date: OnPick<Option<DateChoice>>,
}

impl RenderOnce for SearchFilters {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let sort_label = match self.order {
            PageOrder::BestMatch => "Sort".to_owned(),
            order => format!(
                "Sort: {}",
                page_filters::sort_label(order).unwrap_or("Best match")
            ),
        };
        let person_label = self
            .created_by
            .as_ref()
            .map_or("Created by".to_owned(), |(_, name)| {
                format!("Created by: {name}")
            });
        let date_label = self
            .date
            .map_or("Date".to_owned(), |date| format!("Date: {}", date.label()));
        let (order, on_sort) = (self.order, self.on_sort);
        let sort_menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            page_filters::sort_items(page_filters::menu(menu), order, &on_sort)
        };
        let current = self.created_by.as_ref().map(|(id, _)| *id);
        let (people, on_created_by) = (self.people, self.on_created_by);
        let person_menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            page_filters::person_items(page_filters::menu(menu), &people, current, &on_created_by)
        };
        let (date, on_date) = (self.date, self.on_date);
        let date_menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
            page_filters::date_items(page_filters::menu(menu), date, &on_date)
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
                filter("filter-sort", IconName::ArrowUpDown, sort_label, palette)
                    .when(order != PageOrder::BestMatch, |button| {
                        button.text_color(palette.accent)
                    }),
                Align::Left,
                sort_menu,
            ))
            .child(dropdown(
                "filter-created-by",
                filter(
                    "filter-created-by",
                    IconName::CircleUser,
                    person_label,
                    palette,
                )
                .when(current.is_some(), |button| {
                    button.text_color(palette.accent)
                }),
                Align::Left,
                person_menu,
            ))
            .child(dropdown(
                "filter-date",
                filter("filter-date", IconName::Calendar, date_label, palette)
                    .when(date.is_some(), |button| button.text_color(palette.accent)),
                Align::Left,
                date_menu,
            ))
    }
}

/// The name of a group of rows, such as "Today".
pub fn group_header(name: &'static str, palette: &Palette) -> AnyElement {
    div()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .pt(SPACE)
        .flex()
        .items_center()
        .text_size(TEXT_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .child(name)
        .into_any_element()
}

/// One item of the list that a click opens: "New page" or a page.
pub struct SearchItem {
    /// The index of the item in the list. The element id is `search-item` and this index.
    pub index: usize,
    /// The icon in front of the title.
    pub icon: IconName,
    /// The title, with the letters of the search in bold.
    pub title: AnyElement,
    /// The label that the tests read.
    pub label: String,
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
        .child(div().flex_1().min_w_0().truncate().child(item.title))
        .test_support()
        // The tests read the title of a row from its label.
        .aria_label(item.label)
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
            .w(relative(0.45))
            .h_full()
            .overflow_hidden()
            .px(SPACE_XL)
            .pt(SPACE_XL)
            .flex()
            .flex_col()
            .gap(SPACE)
            .bg(palette.bg_chrome)
            .border_l_1()
            .border_color(palette.divider);
        let Some((title, lines)) = self.page else {
            return pane.into_any_element();
        };
        let untitled = title.is_empty();
        let title = if untitled {
            "Untitled".to_owned()
        } else {
            title
        };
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
fn filter(id: &'static str, icon: IconName, label: String, palette: &Palette) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .rounded(ButtonRounded::Size(RADIUS_FULL))
        .border_1()
        .border_color(palette.border_primary)
        .icon(icon)
        .label(label)
        .dropdown_caret(true)
}
