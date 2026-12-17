//! What: the top of the Library screen: the title with the blue "Create page" button, the tabs
//! Recents, Favorites, and Private, the search field with Sort and Filter, and, in place of the
//! tabs while rows are selected, the bar of the selected rows.
//! Why: these parts only draw what the Library container gives, thus they stay out of it and
//! the container keeps only the query and the rows.
//! How: four components. Each click calls a callback of the container. Sort and Filter show
//! their value in blue when it is set, as in Notion. The bar of the selected rows shows "N
//! selected" and the commands for all of them: Open in tabs, Add to favourites, Edit icon, and
//! Move to trash, which is red. Edit icon opens the icon picker in a popover under its button.

use gpui_kit::{
    App, ClickEvent, Context, Div, Entity, SharedString, Stateful, TestSupportExt as _, Window,
    assets::IconName,
    base::input::InputState,
    component::{
        button::{Button, ButtonRounded, ButtonVariants as _},
        menu::PopupMenu,
        popover::Popover,
    },
    div,
    prelude::*,
};
use mind_core::{DateChoice, PageOrder};

use crate::{
    components::{
        OnClick, OnPick,
        controls::{bar_button, destructive},
        icon_picker::IconPicker,
        page_filters,
        popup_side::{Align, beside, dropdown},
    },
    theme::{
        BORDER, CONTROL_HEIGHT, LINE_HEADING, PICKER_POPOVER_HEIGHT, RADIUS_FULL, RADIUS_SMALL,
        SPACE, SPACE_IN_BORDER, SPACE_XS, TEXT_BODY, TEXT_HEADING, Theme, WEIGHT_BOLD,
        WEIGHT_MEDIUM,
    },
};

/// The title "Library" and the "Create page" button.
#[derive(IntoElement)]
pub struct LibraryTitle {
    /// Makes a new note.
    pub on_create_page: OnClick,
}

impl RenderOnce for LibraryTitle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let on_create_page = self.on_create_page;
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    // In a narrow pane, the title and the button shrink and cut their text with
                    // "…", and nothing leaves the pane.
                    .min_w_0()
                    .truncate()
                    .px(SPACE)
                    .font_family(theme.fonts().heading)
                    .text_size(TEXT_HEADING)
                    .line_height(LINE_HEADING)
                    .font_weight(WEIGHT_BOLD)
                    .text_color(palette.content_primary)
                    .child("Library"),
            )
            .child(
                // As in Notion, the main command of the screen is a button in the accent colour.
                control("library-create-page")
                    .flex_shrink(1.)
                    .min_w_0()
                    .px(SPACE)
                    .bg(palette.accent)
                    .text_color(palette.on_accent)
                    .font_weight(WEIGHT_MEDIUM)
                    .hover(|style| style.bg(palette.accent_hover))
                    .active(|style| style.bg(palette.accent_pressed))
                    .on_click(move |_, window, cx| on_create_page(window, cx))
                    .child(div().min_w_0().truncate().child("Create page"))
                    .test_support(),
            )
    }
}

/// One tab of the Library, as the row shows it.
pub struct SectionTab {
    /// The label, such as "Recents". The element id is `library-tab-` and the label in small
    /// letters.
    pub label: &'static str,
    /// The icon in front of the label.
    pub icon: IconName,
    /// `true` for the selected tab.
    pub selected: bool,
    /// Selects the tab.
    pub on_select: OnClick,
}

/// The tabs Recents, Favorites, and Private, each with an icon. As in Notion, the selected
/// tab is a round pill with a fill, and a tab under the pointer gets a paler fill.
#[derive(IntoElement)]
pub struct SectionTabs {
    /// The tabs, from left to right.
    pub tabs: Vec<SectionTab>,
}

impl RenderOnce for SectionTabs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .flex_none()
            .flex()
            .gap(SPACE_XS)
            .children(self.tabs.into_iter().map(|tab| {
                let on_select = tab.on_select;
                div()
                    .id(SharedString::from(format!(
                        "library-tab-{}",
                        tab.label.to_lowercase()
                    )))
                    .h(CONTROL_HEIGHT)
                    // In a narrow pane, the tabs shrink and cut their labels with "…".
                    .min_w_0()
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .rounded(RADIUS_FULL)
                    .font_weight(WEIGHT_MEDIUM)
                    .cursor_pointer()
                    .map(|this| {
                        if tab.selected {
                            this.bg(palette.bg_pressed)
                                .text_color(palette.content_primary)
                        } else {
                            this.text_color(palette.content_secondary).hover(|style| {
                                style
                                    .bg(palette.bg_hover)
                                    .text_color(palette.content_primary)
                            })
                        }
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(move |_, window, cx| on_select(window, cx))
                    // An icon takes the text size of its parent as its size.
                    .child(div().flex_none().text_size(TEXT_BODY).child(tab.icon))
                    .child(div().min_w_0().truncate().child(tab.label))
                    .test_support()
            }))
    }
}

/// The search field, Sort, and Filter.
#[derive(IntoElement)]
pub struct LibraryToolbar {
    /// The text of the search field.
    pub search: Entity<InputState>,
    /// The order of the table now.
    pub order: PageOrder,
    /// The order that the user picked in Sort, or `None` for the default order.
    pub picked_order: Option<PageOrder>,
    /// `true` in Recents, which always shows the last open first. Then Sort is pale and opens
    /// no menu.
    pub recents: bool,
    /// The choice of the Date filter.
    pub date: Option<DateChoice>,
    /// Picks an order in Sort.
    pub on_sort: OnPick<PageOrder>,
    /// Picks or clears a choice of the Date filter.
    pub on_date: OnPick<Option<DateChoice>>,
}

impl RenderOnce for LibraryToolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *Theme::global(cx);
        let palette = theme.palette();
        let sort_label = match self.picked_order {
            _ if self.recents => "Sort: Last opened".to_owned(),
            None => "Sort".to_owned(),
            Some(order) => page_filters::sort_label(order)
                .map_or("Sort".to_owned(), |label| format!("Sort: {label}")),
        };
        let filters = usize::from(self.date.is_some());
        let filter_label = match filters {
            0 => "Filter".to_owned(),
            count => format!("Filter: {count}"),
        };
        let (order, on_sort) = (self.order, self.on_sort);
        let sort_menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            page_filters::sort_items(page_filters::menu(menu, cx), order, &on_sort)
        };
        let (date, on_date) = (self.date, self.on_date);
        let filter_menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
            page_filters::date_items(
                page_filters::menu(menu, cx).label("Last edited"),
                date,
                &on_date,
            )
        };
        let sort_button = tool_button("library-sort", IconName::ArrowUpDown, sort_label, theme);
        div()
            .flex_none()
            .flex()
            .gap(SPACE)
            .child(
                div()
                    .id("library-search")
                    .flex_1()
                    .min_w_0()
                    .h(CONTROL_HEIGHT)
                    .px(SPACE_IN_BORDER)
                    .flex()
                    .items_center()
                    .gap(SPACE)
                    .rounded(RADIUS_SMALL)
                    .border(BORDER)
                    .border_color(palette.border_primary)
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_BODY)
                            .text_color(palette.content_tertiary)
                            .child(IconName::Search),
                    )
                    .child(div().flex_1().min_w_0().child(self.search))
                    .test_support(),
            )
            .child(match self.recents {
                true => sort_button
                    .text_color(palette.content_tertiary)
                    .into_any_element(),
                false => dropdown(
                    "library-sort",
                    sort_button.when(self.picked_order.is_some(), |button| {
                        button.text_color(palette.accent)
                    }),
                    Align::Left,
                    sort_menu,
                )
                .into_any_element(),
            })
            .child(dropdown(
                "library-filter",
                tool_button("library-filter", IconName::ListFilter, filter_label, theme)
                    .when(filters > 0, |button| button.text_color(palette.accent)),
                // The menu ends at the right edge of the column, as the button does.
                Align::Right,
                filter_menu,
            ))
    }
}

/// The bar of the selected rows: "N selected" and the commands for all of them.
#[derive(IntoElement)]
pub struct SelectionBar {
    /// The count of the selected rows.
    pub count: usize,
    /// `true` when all the selected notes are favourites: the button removes them.
    pub favourites: bool,
    /// The icon picker, while it is open.
    pub icon_picker: Option<IconPicker>,
    /// Opens the selected notes in tabs.
    pub on_open_in_tabs: OnClick,
    /// Adds the selected notes to the favourites, or removes them.
    pub on_favourite: OnClick,
    /// Opens the icon picker.
    pub on_edit_icon: OnClick,
    /// Closes the icon picker.
    pub on_close_icon_picker: OnClick,
    /// Moves the selected notes to the Trash.
    pub on_trash: OnClick,
}

impl RenderOnce for SelectionBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let action =
            |id: &'static str, icon: IconName, label: &'static str| bar_button(id, icon, label, cx);
        let (favourite_icon, favourite_label) = match self.favourites {
            true => (IconName::StarOff, "Remove from favourites"),
            false => (IconName::Star, "Add to favourites"),
        };
        let edit_icon = edit_icon_button(
            self.icon_picker,
            self.on_edit_icon,
            self.on_close_icon_picker,
            cx,
        );
        let count = format!("{} selected", self.count);
        div()
            .id("library-selection")
            .flex_none()
            .h(CONTROL_HEIGHT)
            .flex()
            .items_center()
            .gap(SPACE_XS)
            .child(
                div()
                    .id("library-selection-count")
                    .px(SPACE)
                    .text_color(palette.accent)
                    .font_weight(WEIGHT_MEDIUM)
                    .child(count.clone())
                    .test_support()
                    .aria_label(count),
            )
            .child(
                action(
                    "library-open-in-tabs",
                    IconName::SquareArrowOutUpRight,
                    "Open in tabs",
                )
                .on_click(on_click(self.on_open_in_tabs)),
            )
            .child(
                action("library-favourite", favourite_icon, favourite_label)
                    .on_click(on_click(self.on_favourite)),
            )
            .child(edit_icon)
            .child(
                // Red, as each command that deletes.
                action("library-trash", IconName::Trash, "Move to trash")
                    .custom(destructive(cx))
                    .on_click(on_click(self.on_trash)),
            )
            .test_support()
    }
}

/// "Edit icon": a click opens the icon picker in a popover beside the button. While the picker
/// is open, a click outside it, or on the button, closes it.
fn edit_icon_button(
    icon_picker: Option<IconPicker>,
    on_edit_icon: OnClick,
    on_close_icon_picker: OnClick,
    cx: &App,
) -> impl IntoElement {
    let button = bar_button(
        "library-edit-icon",
        IconName::FaceSlightlySmiling,
        "Edit icon",
        cx,
    );
    beside(
        "library-icon-side",
        Align::Left,
        PICKER_POPOVER_HEIGHT,
        move |side| match icon_picker {
            Some(picker) => Popover::new("library-icon-popover")
                .anchor(side.anchor)
                .open(true)
                .on_open_change(move |open, window, cx| {
                    if !open {
                        on_close_icon_picker(window, cx);
                    }
                })
                .trigger(button)
                .child(picker)
                .into_any_element(),
            None => button.on_click(on_click(on_edit_icon)).into_any_element(),
        },
    )
}

/// Makes a click handler that calls `callback`.
fn on_click(callback: OnClick) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| callback(window, cx)
}

/// A button of the screen: as high as the tabs, with its corners round.
fn control(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(CONTROL_HEIGHT)
        .flex()
        .items_center()
        .rounded(RADIUS_SMALL)
        .cursor_pointer()
}

/// Sort or Filter: a button with a border, an icon, and a label, which opens a menu. It is a
/// GPUI Kit button, because only a button can open a menu. Its size and colours are set here,
/// thus it is the same as the other boxes of the screen.
fn tool_button(id: &'static str, icon: IconName, label: String, theme: Theme) -> Button {
    let palette = theme.palette();
    Button::new(id)
        .ghost()
        .rounded(ButtonRounded::Size(theme.to_px(RADIUS_SMALL)))
        .icon(icon)
        .label(label)
        .h(CONTROL_HEIGHT)
        .px(SPACE_IN_BORDER)
        .gap(SPACE)
        .border(BORDER)
        .border_color(palette.border_primary)
        .text_color(palette.content_secondary)
}
