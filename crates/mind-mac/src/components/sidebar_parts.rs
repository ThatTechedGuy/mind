//! What: This file is responsible for the parts of the sidebar. They are the search box, the rows
//! that do one thing, the section headers, the row of a note, and the line at the bottom of the
//! list.
//! Why: these parts only draw what the sidebar gives, thus they stay out of it. The sidebar
//! keeps the library, the selection, the rename, and the open menu and popover.
//! How: functions and a component with props. Each click calls a callback of the sidebar. The
//! row of a note gets its icon and its `…` button as elements, because the sidebar makes them
//! with its state. As in Notion, the chevron of a page takes the place of its icon while the
//! pointer is on the row, thus all the titles of one level line up.

use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Div, ElementId, EmptyView, Entity, EntityId,
    Rems, Role, SharedString, TestSupportExt as _, Window,
    assets::IconName,
    base::input::{Escape, InputState},
    component::tooltip::Tooltip,
    div,
    prelude::*,
};
use mind_core::PageId;

use crate::{
    components::{
        OnClick,
        chevron::chevron,
        controls::{ControlStates as _, ShowOnHover as _, icon_button, section_header},
        drop_line::DRAGGED_OPACITY,
    },
    theme::{
        BORDER, ICON_BUTTON, Palette, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_2XS, SPACE_IN_BORDER,
        SPACE_XS, TEXT_BODY, TREE_INDENT, TREE_INDENT_LEVELS, Theme, WEIGHT_REGULAR,
    },
};

/// The space at each side of the sidebar. The scrollbar is in the space on the right.
pub const GUTTER: Rems = SPACE;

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
        .border(BORDER)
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

/// The "Favourites" header, in the same style as the "Private" header.
pub fn favourites_header(palette: &Palette) -> impl IntoElement {
    section_header("Favourites", palette)
        .id("favourites")
        // Lets the tests find the section.
        .test_support()
}

/// The "Private" header with its two buttons: the first makes a database, and the `+` makes a note. As
/// in Notion, the buttons show only while the pointer is on this row.
pub fn private_header(
    palette: &'static Palette,
    on_create: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_create_database: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    // A clear colour, not `invisible`, keeps a button in its place and lets it get the click.
    let button = |id: &'static str, icon| {
        icon_button(id, icon, ICON_BUTTON, palette)
            .text_color(palette.content_secondary.alpha(0.))
            .group_hover("private-header", |style| {
                style.text_color(palette.content_secondary)
            })
    };
    section_header("Private", palette)
        // The list does not limit the width of an item, thus the header sets it.
        .w_full()
        .group("private-header")
        // The `+` button is a box, thus less space on its side.
        .pr(SPACE_XS)
        .justify_between()
        .child(
            div()
                .flex()
                .gap(SPACE_2XS)
                .child(
                    button("new-database", IconName::Database)
                        .tooltip(|window, cx| Tooltip::new("New database").build(window, cx))
                        .on_click(on_create_database)
                        .test_support()
                        .role(Role::Button)
                        .aria_label("New database"),
                )
                .child(
                    button("new-page", IconName::Plus)
                        .on_click(on_create)
                        .test_support(),
                ),
        )
}

/// The space at the left of the icon of a row of the page tree with `depth` pages above it. The
/// drop line of a drag starts there also.
pub fn tree_indent(depth: usize) -> Rems {
    SPACE + TREE_INDENT * depth.min(TREE_INDENT_LEVELS) as f32
}

/// The value that a drag of a row of the page tree carries.
#[derive(Debug, Clone, Copy)]
pub struct DraggedPage {
    /// The view of the row.
    pub view: EntityId,
    /// The page of the row.
    pub page: PageId,
    /// Whether the row is a favourite. Its drag changes only the order of the favourites.
    pub favourite: bool,
}

/// The element ids of the parts of a row. Each section of the list has its own ids, thus the two
/// rows of one page do not mix. The tests find the parts by them.
pub struct RowIds {
    /// The row itself.
    pub row: &'static str,
    /// The icon of the note.
    pub icon: &'static str,
    /// The chevron of a page with pages inside.
    pub chevron: &'static str,
    /// The `…` button.
    pub menu: &'static str,
    /// The `+` button.
    pub add: &'static str,
}

/// The parts of a row that come from the tree of the pages.
pub struct TreePart {
    /// The id of the page. The chevron keeps its turn under it.
    pub key: ElementId,
    /// The number of pages above the page. It gives the indent of the row.
    pub depth: usize,
    /// Whether the page is open, or `None` when it has no pages inside and thus no chevron.
    pub open: Option<bool>,
    /// Opens or closes the page. A click on the chevron calls it.
    pub on_toggle: OnClick,
    /// Makes a page inside the page. A click on the `+` button calls it.
    pub on_add: OnClick,
    /// The value that a drag of the row carries, or `None` for a row that does not move.
    pub drag: Option<DraggedPage>,
    /// `true` while a drag moves the page. The row is then pale.
    pub dragged: bool,
}

/// The row of one note: an indent, its icon or its chevron, its title or the input of a rename, and
/// its `…` and `+` buttons.
#[derive(IntoElement)]
pub struct NoteRow {
    /// The element ids of the row and its parts.
    pub ids: &'static RowIds,
    /// The index of the row in its section, for the element ids.
    pub index: usize,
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
    /// The parts that come from the tree.
    pub tree: TreePart,
    /// Opens the note. A click calls it.
    pub on_open: OnClick,
    /// Renames the note in the row. The second click of a double-click calls it.
    pub on_rename: OnClick,
}

impl RenderOnce for NoteRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let (ids, index) = (self.ids, self.index);
        let (on_open, on_rename) = (self.on_open, self.on_rename);
        let renaming = self.rename.is_some();
        let TreePart { depth, dragged, .. } = self.tree;
        // While the row has the input, a drag selects its text.
        let drag = self.tree.drag.filter(|_| !renaming);
        let add_id = (ids.add, index as u64);
        let add_button = self.tree.add_button(add_id, &self.group, palette);
        let chevron_id = (ids.chevron, index as u64);
        let icon = (self.tree).icon_or_chevron(self.icon, chevron_id, &self.group, palette);
        div()
            .id((ids.row, index as u64))
            .group(self.group)
            // The list does not limit the width of a row, thus the row sets it.
            .w_full()
            .h(ROW_HEIGHT)
            .px(SPACE)
            .pl(tree_indent(depth))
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
            .control_states(palette)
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
            // The list shows where the page goes, thus the drag shows no image of its own.
            .when_some(drag, |row, drag| {
                row.on_drag(drag, |_, _, _, cx| cx.new(|_| EmptyView))
            })
            .when(dragged, |row| row.opacity(DRAGGED_OPACITY))
            .test_support()
            // The tests read the title of a row from its label.
            .aria_label(self.title.clone())
            .child(icon)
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
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(SPACE_2XS)
                    .child(self.menu_button)
                    .child(add_button),
            )
    }
}

impl TreePart {
    /// The start of the row: `icon`, the icon of the page. When the page has pages inside, the
    /// chevron takes the place of the icon while the pointer is on the row `group`. A click on the
    /// chevron does not reach the row, which would open the note.
    fn icon_or_chevron(
        self,
        icon: AnyElement,
        id: (&'static str, u64),
        group: &SharedString,
        palette: &Palette,
    ) -> AnyElement {
        let Some(open) = self.open else {
            return icon;
        };
        let on_toggle = self.on_toggle;
        div()
            .relative()
            .flex_none()
            .child(
                div()
                    .group_hover(group.clone(), |style| style.opacity(0.))
                    .child(icon),
            )
            .child(
                div()
                    .id(id)
                    .absolute()
                    // A little larger than the icon, thus it is easy to click.
                    .inset(-SPACE_2XS)
                    .flex()
                    .items_center()
                    .justify_center()
                    .show_on_hover(group.clone())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_toggle(window, cx);
                    })
                    .child(chevron(self.key, open, palette))
                    .test_support()
                    .role(Role::Button)
                    .aria_label("Pages inside")
                    .aria_expanded(open),
            )
            .into_any_element()
    }

    /// The `+` button at the end of the row. It shows while the pointer is on the row `group`.
    fn add_button(
        &self,
        id: (&'static str, u64),
        group: &SharedString,
        palette: &Palette,
    ) -> impl IntoElement + use<> {
        let on_add = self.on_add.clone();
        icon_button(id, IconName::Plus, ICON_BUTTON, palette)
            .show_on_hover(group.clone())
            .on_click(move |_, window, cx| {
                // The click must not also reach the row, which would open the note.
                cx.stop_propagation();
                on_add(window, cx);
            })
            .test_support()
            .role(Role::Button)
            .aria_label("Add a page inside")
    }
}

/// The line at the bottom of the list. It goes across the full sidebar, also into its padding
/// on the left.
pub fn bottom_line(palette: &'static Palette) -> impl IntoElement {
    div()
        .absolute()
        .bottom_0()
        .left(-GUTTER)
        .right_0()
        .h(BORDER)
        .bg(palette.divider)
}
