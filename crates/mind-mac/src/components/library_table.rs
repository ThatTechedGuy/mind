//! What: the table of the Library screen: the header with a checkbox, Title, Last edited time,
//! Last visited time, and Created, one row for each note, and a line of text when the table has
//! no rows.
//! Why: the table only draws what the Library container gives, thus it stays out of it. The
//! container keeps the query, the rows, the selection, and the scroll position.
//! How: `LibraryTable` draws the header and the body. The body is a list that the container
//! makes, thus the container makes only the rows on the screen and loads the next rows in time.
//! `library_row` makes one row: a checkbox, the icon and the title, the times, and the `…`
//! button of the menu of the note. As in Notion, the checkbox and the `…` button show while the
//! pointer is on the row, and all the checkboxes show while rows are selected. A right-click
//! opens the same menu as the `…` button. A click on a header sorts by its column, and a click
//! on a row opens its note.

use std::{rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Pixels, Rgba, Role, SharedString,
    TestSupportExt as _, Toggled, Window,
    assets::IconName,
    component::menu::{ContextMenuExt as _, PopupMenu},
    div,
    prelude::*,
    px,
};
use mind_core::{Direction, PageOrder, PageRow};

use crate::{
    components::{
        OnClick, OnPick, page_bar::time_ago, page_filters::title_text, page_row::page_icon,
    },
    theme::{
        ICON_BUTTON, ICON_SIZE, Palette, SPACE, SPACE_XS, TABLE_ROW_HEIGHT, TEXT_SMALL, Theme,
        WEIGHT_REGULAR,
    },
};

/// The width of each time column of the table.
const DATE_WIDTH: Pixels = px(140.);

/// The group of the header, thus its checkbox shows while the pointer is on it.
const HEADER_GROUP: &str = "library-header";

/// Builds the menu of a row when the user right-clicks it.
pub type MenuBuilder = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// A column of the table. A click on its header sorts the table by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The title of the note.
    Title,
    /// The time of the last change.
    Edited,
    /// The time that a tab last showed the note.
    Visited,
    /// The time that the note was made.
    Created,
}

impl Column {
    /// The order by this column in `direction`.
    pub fn order(self, direction: Direction) -> PageOrder {
        match self {
            Self::Title => PageOrder::Title(direction),
            Self::Edited => PageOrder::Edited(direction),
            Self::Visited => PageOrder::Visited(direction),
            Self::Created => PageOrder::Created(direction),
        }
    }

    /// The direction of the order when this column is sorted again, or for the first time: A
    /// to Z for titles, and the newest first for times.
    pub fn next(self, order: PageOrder) -> Direction {
        match order {
            _ if order == self.order(Direction::Ascending) => Direction::Descending,
            _ if order == self.order(Direction::Descending) => Direction::Ascending,
            _ if self == Self::Title => Direction::Ascending,
            _ => Direction::Descending,
        }
    }
}

/// What the body of the table shows.
pub enum TableBody {
    /// The first answer is on the way: nothing.
    Loading,
    /// No rows: this text.
    Empty(&'static str),
    /// The list of the rows and its scrollbar, which the container makes.
    Rows(AnyElement, AnyElement),
}

/// The table.
#[derive(IntoElement)]
pub struct LibraryTable {
    /// The order of the table now. Its column shows an arrow.
    pub order: PageOrder,
    /// `false` in Recents, where the order is always the last open first. Then a header does
    /// nothing.
    pub sortable: bool,
    /// Sorts the table by a column. The container gives the new order from `Column::next`.
    pub on_sort: OnPick<Column>,
    /// The state of the checkbox of the header: `Some(true)` when all the rows are selected,
    /// `Some(false)` when none is, and `None` when some are.
    pub select_all: Option<bool>,
    /// Selects all the rows, or none when all are selected.
    pub on_select_all: OnClick,
    /// The body of the table.
    pub body: TableBody,
}

impl RenderOnce for LibraryTable {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let header = |column: Column, label: &'static str| {
            let arrow = [Direction::Ascending, Direction::Descending]
                .into_iter()
                .find(|&direction| column.order(direction) == self.order)
                .map(|direction| match direction {
                    Direction::Ascending => IconName::ArrowUp,
                    Direction::Descending => IconName::ArrowDown,
                });
            let on_sort = self.on_sort.clone();
            div()
                .id(SharedString::from(format!(
                    "library-header-{}",
                    label.to_lowercase().replace(' ', "-")
                )))
                .h_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap(SPACE_XS)
                .when(arrow.is_some(), |cell| {
                    cell.text_color(palette.content_primary)
                })
                .when(self.sortable, |cell| {
                    cell.cursor_pointer()
                        .hover(|style| style.text_color(palette.content_primary))
                        .on_click(move |_, window, cx| on_sort(column, window, cx))
                })
                .child(div().truncate().child(label))
                .children(arrow.map(|arrow| div().size(ICON_SIZE).flex_none().child(arrow)))
        };
        let date_header = |column, label| header(column, label).flex_none().w(DATE_WIDTH);
        let header = table_row(palette.divider)
            .id(HEADER_GROUP)
            .group(HEADER_GROUP)
            .text_color(palette.content_secondary)
            .child(checkbox(
                "library-select-all",
                self.select_all,
                self.select_all != Some(false),
                HEADER_GROUP.into(),
                palette,
                self.on_select_all,
            ))
            .child(header(Column::Title, "Title").flex_1().test_support())
            .child(date_header(Column::Edited, "Last edited time").test_support())
            .child(date_header(Column::Visited, "Last visited time").test_support())
            .child(date_header(Column::Created, "Created").test_support())
            // The place of the `…` button of the rows, thus the columns line up.
            .child(div().flex_none().w(ICON_BUTTON));
        let body = div().id("library-body").flex_1().min_h_0().relative();
        let body = match self.body {
            TableBody::Loading => body,
            TableBody::Empty(text) => body.child(
                div()
                    .id("library-empty")
                    .h(TABLE_ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .text_color(palette.content_tertiary)
                    .child(text)
                    .test_support(),
            ),
            TableBody::Rows(rows, scrollbar) => body.child(rows).child(scrollbar),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            .child(body.test_support())
    }
}

/// One row of the table, as the container gives it.
pub struct LibraryRow<'a> {
    /// The note and its times.
    pub row: &'a PageRow,
    /// The place of the row in the table.
    pub index: usize,
    /// The time now, for times such as "8h ago".
    pub now: SystemTime,
    /// The colours.
    pub palette: &'static Palette,
    /// `true` when the row is selected.
    pub checked: bool,
    /// `true` while rows are selected: then all the checkboxes show.
    pub selecting: bool,
    /// `true` while the menu or the rename popover of the row is open: the row keeps the hover
    /// colour.
    pub menu_open: bool,
    /// The `…` button, which the container makes with the group `row_group(index)`.
    pub menu_button: AnyElement,
    /// Builds the menu of the note on a right-click.
    pub menu: MenuBuilder,
    /// Opens the note.
    pub on_open: OnClick,
    /// Selects the row, or takes it out of the selection.
    pub on_check: OnClick,
}

/// The group of the row at `index`: its checkbox and its `…` button show while the pointer is
/// on it.
pub fn row_group(index: usize) -> SharedString {
    SharedString::from(format!("library-row-{index}"))
}

/// Makes the row.
pub fn library_row(row: LibraryRow) -> AnyElement {
    let LibraryRow {
        row,
        index,
        now,
        palette,
        checked,
        selecting,
        menu_open,
        menu_button,
        menu,
        on_open,
        on_check,
    } = row;
    // The tests read the title of a row from its label.
    let label = match row.page().title() {
        "" => "Untitled".to_owned(),
        title => title.to_owned(),
    };
    let time = |id: &'static str, time: Option<SystemTime>| {
        let text = time.map(|time| time_ago(time, now)).unwrap_or_default();
        div()
            .id((id, index as u64))
            .flex_none()
            .w(DATE_WIDTH)
            .truncate()
            .text_color(palette.content_secondary)
            .child(text.clone())
            .test_support()
            .aria_label(text)
    };
    table_row(palette.divider)
        .id(("library-row", index as u64))
        .group(row_group(index))
        .cursor_pointer()
        .map(|this| match (checked, menu_open) {
            // A selected row keeps its blue, also under the pointer, as in Notion.
            (true, _) => this.bg(selected_fill(palette)),
            (false, true) => this.bg(palette.bg_hover),
            (false, false) => this.hover(|style| style.bg(palette.bg_hover)),
        })
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(move |_, window, cx| on_open(window, cx))
        .child(checkbox(
            ("library-row-check", index as u64),
            Some(checked),
            selecting,
            row_group(index),
            palette,
            on_check,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(SPACE)
                .text_color(palette.content_primary)
                .child(page_icon(row.page(), ("library-row-icon", index as u64)))
                // `truncate` cuts a long title with "…" and keeps it on one line. The letters
                // that match the search are bold.
                .child(div().min_w_0().truncate().child(title_text(row, palette))),
        )
        .child(time("library-row-edited", Some(row.edited())))
        .child(time("library-row-visited", row.opened()))
        .child(time("library-row-created", Some(row.page().created())))
        .child(menu_button)
        .test_support()
        .aria_label(label)
        .context_menu(move |popup, window, cx| menu(popup, window, cx))
        .into_any_element()
}

/// A checkbox: `Some(checked)`, or `None` when only some of the rows are checked. A clear box
/// shows only while the pointer is on `group`, unless `shown`. A click calls `on_toggle`, and
/// does not reach the row.
fn checkbox(
    id: impl Into<ElementId>,
    state: Option<bool>,
    shown: bool,
    group: SharedString,
    palette: &Palette,
    on_toggle: OnClick,
) -> AnyElement {
    let (mark, toggled) = match state {
        Some(true) => (Some(IconName::Check), Toggled::True),
        Some(false) => (None, Toggled::False),
        None => (Some(IconName::Minus), Toggled::Mixed),
    };
    div()
        .id(id)
        .flex_none()
        .size(ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .cursor_pointer()
        .map(|this| match mark {
            // As in Notion, a checked box has the accent fill, with a mark in the colour for text on it.
            Some(_) => this.bg(palette.accent).text_color(palette.on_accent),
            None => this
                .border_1()
                .border_color(palette.content_tertiary)
                .hover(|style| style.bg(palette.bg_hover)),
        })
        // A clear box, not a hidden one, keeps its place, thus the title does not move.
        .when(!shown && mark.is_none(), |this| {
            this.opacity(0.)
                .group_hover(group, |style| style.opacity(1.))
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_toggle(window, cx);
        })
        // An icon takes the text size of its parent as its size.
        .children(mark.map(|mark| div().text_size(TEXT_SMALL).child(mark)))
        .test_support()
        .role(Role::CheckBox)
        .aria_toggled(toggled)
        .into_any_element()
}

/// The fill of a selected row: the accent blue, pale enough for the text on it.
fn selected_fill(palette: &Palette) -> Rgba {
    Rgba {
        a: 0.12,
        ..palette.accent
    }
}

/// A row of the table, or its header: the cells in a line, with a line under them.
fn table_row(divider: Rgba) -> Div {
    div()
        .w_full()
        .h(TABLE_ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .border_b_1()
        .border_color(divider)
        .font_weight(WEIGHT_REGULAR)
}
