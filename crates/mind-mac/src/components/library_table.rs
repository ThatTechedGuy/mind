//! What: This file is responsible for the table of the Library screen. The header has a checkbox,
//! Title, Last edited time, Last visited time, and Created. The table has one row for each note. It
//! shows a line of text when it has no rows.
//! Why: the table only draws what the Library container gives, thus it stays out of it. The
//! container keeps the query, the rows, the selection, and the scroll position.
//! How: `LibraryTable` draws the header and the body. The body is a list that the container
//! makes, thus the container makes only the rows on the screen and loads the next rows in time.
//! `library_row` makes one row: a checkbox, the icon and the title, the times, and the `…`
//! button of the menu of the note. As in Notion, the checkbox and the `…` button show while the
//! pointer is on the row, and all the checkboxes show while rows are selected. A right-click
//! asks the container to open the same menu as the `…` button, at the pointer. A click on a header sorts by its column, and a click
//! on a row opens its note.

use std::time::SystemTime;

use gpui_kit::{
    AnyElement, App, Div, MouseButton, Pixels, Rgba, SharedString, TestSupportExt as _, Window,
    assets::IconName, div, prelude::*,
};
use mind_core::{Direction, PageOrder, PageRow, time_ago};

use crate::{
    components::{
        OnClick, OnPick, controls::checkbox, page_filters::title_text, page_row::page_icon,
    },
    theme::{
        BORDER, ICON_BUTTON, ICON_SIZE, Palette, SPACE, SPACE_XS, TABLE_DATE_WIDTH,
        TABLE_ROW_HEIGHT, TABLE_TITLE_MIN_WIDTH, Theme, WEIGHT_REGULAR,
    },
};

/// The group of the header, thus its checkbox shows while the pointer is on it.
const HEADER_GROUP: &str = "library-header";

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

/// The time columns: Last edited, Last visited, and Created. They fold from the right.
const DATE_COLUMNS: usize = 3;

/// How many time columns fit in a table `width` wide, when `rem` is the size of a rem. The
/// Title keeps `TABLE_TITLE_MIN_WIDTH`, and the columns fold from the right: Created first.
pub fn visible_dates(width: Pixels, rem: Pixels) -> usize {
    // A row has the space at its two sides, the checkbox, the Title, the `…` button, and a gap
    // between each two cells. Each time column adds its width and one gap.
    let fixed = SPACE.0 * 4. + ICON_SIZE.0 + TABLE_TITLE_MIN_WIDTH.0 + ICON_BUTTON.0;
    let room = width / rem - fixed;
    ((room / (TABLE_DATE_WIDTH.0 + SPACE.0)).max(0.) as usize).min(DATE_COLUMNS)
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
    /// How many time columns show, from `visible_dates`.
    pub dates: usize,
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
        let date_header = |column, label| header(column, label).flex_none().w(TABLE_DATE_WIDTH);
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
                Some(self.on_select_all),
            ))
            .child(header(Column::Title, "Title").flex_1().test_support())
            .when(self.dates > 0, |row| {
                row.child(date_header(Column::Edited, "Last edited time").test_support())
            })
            .when(self.dates > 1, |row| {
                row.child(date_header(Column::Visited, "Last visited time").test_support())
            })
            .when(self.dates > 2, |row| {
                row.child(date_header(Column::Created, "Created").test_support())
            })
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
    /// How many time columns show, as in `LibraryTable`.
    pub dates: usize,
    /// `true` while the menu or the rename popover of the row is open: the row keeps the hover
    /// colour.
    pub menu_open: bool,
    /// The `…` button, which the container makes with the group `row_group(index)`.
    pub menu_button: AnyElement,
    /// Opens the menu of the note at the pointer. A right-click calls it.
    pub on_context_menu: OnClick,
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
        dates,
        menu_open,
        menu_button,
        on_context_menu,
        on_open,
        on_check,
    } = row;
    // The tests read the title of a row from its label.
    let label = super::shown_title(row.page().title()).to_owned();
    let time = |id: &'static str, time: Option<SystemTime>| {
        let text = time.map(|time| time_ago(time, now)).unwrap_or_default();
        div()
            .id((id, index as u64))
            .flex_none()
            .w(TABLE_DATE_WIDTH)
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
            (true, _) => this.bg(palette.selected_row()),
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
            Some(on_check),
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
        .when(dates > 0, |row_| {
            row_.child(time("library-row-edited", Some(row.edited())))
        })
        .when(dates > 1, |row_| {
            row_.child(time("library-row-visited", row.opened()))
        })
        .when(dates > 2, |row_| {
            row_.child(time("library-row-created", Some(row.page().created())))
        })
        .child(menu_button)
        .test_support()
        .aria_label(label)
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            cx.stop_propagation();
            on_context_menu(window, cx);
        })
        .into_any_element()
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
        .border_b(BORDER)
        .border_color(divider)
        .font_weight(WEIGHT_REGULAR)
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::*;

    /// The time columns fold from the right as the table gets narrow, and never go below 0 or
    /// above 3. At 16 px for a rem: 4 spaces, the checkbox, the Title (160), and the `…` button
    /// take 228 px, and each time column takes 148 px.
    #[test]
    fn time_columns_fold_as_the_table_gets_narrow() {
        let rem = px(16.);
        for (width, columns) in [
            (0., 0),
            (375., 0),
            (376., 1),
            (523., 1),
            (524., 2),
            (671., 2),
            (672., 3),
            (5000., 3),
        ] {
            assert_eq!(visible_dates(px(width), rem), columns, "at {width} px");
        }
        // At 150%, a rem is 24 px, and the same table needs 1.5 times the width.
        assert_eq!(visible_dates(px(564.), px(24.)), 1);
        assert_eq!(visible_dates(px(563.), px(24.)), 0);
    }
}
