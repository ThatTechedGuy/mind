//! What: the parts of the sidebar: the search box, the rows that do one thing, the section
//! headers, the row of a note, the "View all" row, and the line and fade at the bottom of the
//! list.
//! Why: these parts only draw what the sidebar gives, thus they stay out of it. The sidebar
//! keeps the library, the selection, the rename, and the open menu and popover.
//! How: functions and a component with props. Each click calls a callback of the sidebar. The
//! row of a note gets its icon and its `…` button as elements, because the sidebar makes them
//! with its state.

use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, Entity, Pixels, SharedString, TestSupportExt as _,
    UniformListScrollHandle, Window,
    assets::IconName,
    base::input::{Escape, InputState},
    canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::*,
    px, size,
};

use crate::{
    components::OnClick,
    theme::{
        BORDER, ICON_BUTTON, Palette, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_IN_BORDER, SPACE_XS,
        TEXT_BODY, TEXT_SMALL, Theme, WEIGHT_MEDIUM, WEIGHT_REGULAR,
    },
};

/// The space at each side of the sidebar. The scrollbar is in the space on the right.
pub const GUTTER: Pixels = SPACE;

/// The height of the fade at the bottom of the list.
const FADE_HEIGHT: Pixels = px(32.);

/// The search box at the top. As in Notion, a box with a thin border and the word in muted
/// text, thus it looks like a search field and not like a command.
pub fn search_box(
    palette: &'static Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement + Styled {
    div()
        .id("search")
        .mb(SPACE)
        .h(ROW_HEIGHT)
        // Inside the 1 px border, thus the icon and text line up with the rows below.
        .px(SPACE_IN_BORDER)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .border_1()
        .border_color(palette.border_primary)
        .bg(palette.bg_base)
        .font_weight(WEIGHT_REGULAR)
        .text_color(palette.content_tertiary)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(palette.bg_hover)
                .border_color(palette.content_tertiary)
                .text_color(palette.content_secondary)
        })
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(on_click)
        .child(div().text_size(TEXT_BODY).child(IconName::Search))
        .child("Search")
        .test_support()
}

/// A row that does one thing, such as "Create page", "Library", or "Settings": an icon and a
/// label in medium weight, thus it stands out from the titles of the notes.
pub fn nav_row(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    palette: &'static Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement + Styled {
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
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
        .on_click(on_click)
        // An icon takes the text size of its parent as its size.
        .child(div().text_size(TEXT_BODY).child(icon))
        .child(label)
        .test_support()
}

/// The "Favourites" header, in the same style as the "Private" header.
pub fn favourites_header(palette: &Palette) -> Div {
    div()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .text_size(TEXT_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .child("Favourites")
}

/// The "Private" header with its `+` button, which makes a note. As in Notion, the `+` button
/// shows only while the pointer is on this row.
pub fn private_header(
    palette: &'static Palette,
    on_create: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .group("private-header")
        .h(ROW_HEIGHT)
        .pl(SPACE)
        // The `+` button is a box, thus less space on its side.
        .pr(SPACE_XS)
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
                .size(ICON_BUTTON)
                .flex()
                .items_center()
                .justify_center()
                .rounded(RADIUS_SMALL)
                .text_size(TEXT_BODY)
                // A clear colour, not `invisible`, keeps the button in its place and lets it
                // get the click.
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
                .on_click(on_create)
                .child(IconName::Plus)
                .test_support(),
        )
}

/// The "View all" row under the notes. It opens the Library in the active tab.
pub fn view_all_row(
    palette: &'static Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id("view-all")
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .font_weight(WEIGHT_REGULAR)
        .text_color(palette.content_secondary)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(palette.bg_hover)
                .text_color(palette.content_primary)
        })
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(on_click)
        .child(
            div()
                .flex_none()
                .text_size(TEXT_BODY)
                .child(IconName::Ellipsis),
        )
        .child("View all")
        .test_support()
        .into_any_element()
}

/// The row of one note: its icon, its title or the input of a rename, and its `…` button.
#[derive(IntoElement)]
pub struct NoteRow {
    /// The element id of the row and its index in its section. The tests find the rows by them.
    pub id: (&'static str, usize),
    /// The hover group of the row. The `…` button shows while the pointer is in it.
    pub group: SharedString,
    /// The icon of the note.
    pub icon: AnyElement,
    /// The title. A note with no title shows "Untitled".
    pub title: String,
    /// `true` for the note of the active tab.
    pub selected: bool,
    /// `true` while the menu or the rename popover of the row is open. The row then keeps the
    /// hover colour.
    pub open_above: bool,
    /// The input of the rename in this row, and the callback for Esc in it, if the user
    /// renames the note now.
    pub rename: Option<(Entity<InputState>, OnClick)>,
    /// The `…` button.
    pub menu_button: AnyElement,
    /// Opens the note. A click calls it.
    pub on_open: OnClick,
    /// Renames the note in the row. The second click of a double-click calls it.
    pub on_rename: OnClick,
}

impl RenderOnce for NoteRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let (row_id, index) = self.id;
        let (on_open, on_rename) = (self.on_open, self.on_rename);
        let renaming = self.rename.is_some();
        div()
            .id((row_id, index as u64))
            .group(self.group)
            // The list does not limit the width of a row, thus the row sets it.
            .w_full()
            .h(ROW_HEIGHT)
            .px(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .rounded(RADIUS_SMALL)
            // The note titles are not bold, thus the rows above and below the list stand out
            // from them.
            .font_weight(WEIGHT_REGULAR)
            .text_color(if self.selected {
                palette.content_primary
            } else {
                palette.content_secondary
            })
            .when(self.selected, |this| this.bg(palette.sidebar_selected))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(palette.bg_hover)
                    .text_color(palette.content_primary)
            })
            .active(|style| style.bg(palette.bg_pressed))
            .when(self.open_above, |this| this.bg(palette.bg_hover))
            // A click opens the note. The second click of a double-click renames it. While the
            // row has the input, its clicks move the caret and do nothing more.
            .when(!renaming, |row| {
                row.on_click(move |event, window, cx| {
                    if event.click_count() == 2 {
                        on_rename(window, cx);
                    } else {
                        on_open(window, cx);
                    }
                })
            })
            .test_support()
            // The tests read the title of a row from its label.
            .aria_label(self.title.clone())
            .child(self.icon)
            .child(match self.rename {
                // The input does not use Esc, and sends it up to this element.
                Some((input, on_escape)) => div()
                    .flex_1()
                    .min_w_0()
                    .on_action(move |_: &Escape, window, cx| on_escape(window, cx))
                    .child(input),
                // `truncate` cuts a long title with "…" and keeps it on one line.
                None => div().flex_1().min_w_0().truncate().child(self.title),
            })
            .child(self.menu_button)
    }
}

/// The line and the fade at the bottom of the list. The line always shows. The fade shows only
/// while more rows are below.
pub fn bottom_edge(
    scroll: &UniformListScrollHandle,
    palette: &'static Palette,
) -> impl IntoElement {
    // `clone` gives a second handle to the same scroll position, not a copy of the list.
    let scroll = scroll.clone();
    // A canvas draws at each frame with no new render. Thus the check below uses the scroll
    // position of this frame, also while the user scrolls.
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            // `Some(false)` means the rows do not fit and the last row is not on the screen.
            if scroll.is_scrolled_to_end() == Some(false) {
                // The fade has the sidebar color at the bottom and is clear at the top. GPUI
                // cannot blur what is behind an element, thus a fade is the nearest effect.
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
                point(bounds.left(), bounds.bottom() - BORDER),
                size(bounds.size.width, BORDER),
            );
            window.paint_quad(fill(line, palette.divider));
        },
    )
    // The edge goes across the full sidebar, also into its padding on the left.
    .absolute()
    .bottom_0()
    .left(-GUTTER)
    .right_0()
    .h(FADE_HEIGHT)
}
