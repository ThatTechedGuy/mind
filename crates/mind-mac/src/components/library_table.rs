//! What: the table of the Library screen: the header with Title, Last edited, and Created, one
//! row for each note, and a line of text when the table has no rows.
//! Why: the table only draws what the Library container gives, thus it stays out of it. The
//! container keeps the query, the rows, and the scroll position.
//! How: `LibraryTable` draws the header and the body. The body is a list that the container
//! makes, thus the container makes only the rows on the screen and loads the next rows in time.
//! `library_row` makes one row. A click on a header sorts by its column, and a click on a row
//! opens its note.

use std::time::SystemTime;

use gpui_kit::{
    AnyElement, App, Div, Pixels, Rgba, SharedString, TestSupportExt as _, Window,
    assets::IconName, div, prelude::*, px,
};
use mind_core::{Direction, PageOrder, PageRow};

use crate::{
    components::{OnClick, OnPick, page_bar::time_ago, page_filters::title_text},
    theme::{
        ICON_SIZE, Palette, SPACE, SPACE_XS, TABLE_ROW_HEIGHT, TEXT_BODY, Theme, WEIGHT_REGULAR,
    },
};

/// The width of each date column of the table.
const DATE_WIDTH: Pixels = px(160.);

/// A column of the table. A click on its header sorts the table by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The title of the note.
    Title,
    /// The time of the last change.
    Edited,
    /// The time that the note was made.
    Created,
}

impl Column {
    /// The order by this column in `direction`.
    pub fn order(self, direction: Direction) -> PageOrder {
        match self {
            Self::Title => PageOrder::Title(direction),
            Self::Edited => PageOrder::Edited(direction),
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
                .child(label)
                .children(arrow.map(|arrow| div().size(ICON_SIZE).flex_none().child(arrow)))
        };
        let header = table_row(palette.divider)
            .text_color(palette.content_secondary)
            .child(header(Column::Title, "Title").flex_1().test_support())
            .child(
                header(Column::Edited, "Last edited")
                    .flex_none()
                    .w(DATE_WIDTH)
                    .test_support(),
            )
            .child(
                header(Column::Created, "Created")
                    .flex_none()
                    .w(DATE_WIDTH)
                    .test_support(),
            );
        let body = div().flex_1().min_h_0().relative();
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
            .child(body)
    }
}

/// The row of `row` at `index`: the page icon and the title, and the two dates. A click calls
/// `on_open`.
pub fn library_row(
    row: &PageRow,
    index: usize,
    now: SystemTime,
    palette: &Palette,
    on_open: OnClick,
) -> AnyElement {
    // The tests read the title of a row from its label.
    let label = match row.page().title() {
        "" => "Untitled".to_owned(),
        title => title.to_owned(),
    };
    let date = |time| {
        div()
            .flex_none()
            .w(DATE_WIDTH)
            .text_color(palette.content_secondary)
            .child(time_ago(time, now))
    };
    table_row(palette.divider)
        .id(("library-row", index as u64))
        .cursor_pointer()
        .hover(|style| style.bg(palette.bg_hover))
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(move |_, window, cx| on_open(window, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(SPACE)
                .text_color(palette.content_primary)
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_BODY)
                        .text_color(palette.content_secondary)
                        .child(IconName::FileText),
                )
                // `truncate` cuts a long title with "…" and keeps it on one line. The letters
                // that match the search are bold.
                .child(div().min_w_0().truncate().child(title_text(row, palette))),
        )
        .child(date(row.edited()))
        .child(date(row.page().created()))
        .test_support()
        .aria_label(label)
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
        .border_b_1()
        .border_color(divider)
        .font_weight(WEIGHT_REGULAR)
}
