//! What: the search window that opens over the app when the user adds a tab with `+`, or clicks
//! "Search" in the sidebar: a search field, the Sort, Created by, and Date filters, a "New page"
//! row, the recent pages, and a preview of the selected page on the right.
//! Why: as in the Notion app, a new tab starts with a quick way to open a page, or to make one,
//! in that tab, and the sidebar has the same way to find a page for the current tab.
//! How: each change of the text or of a filter sends one query to the database, which answers on
//! its own thread. The list draws only the rows on the screen and asks the database for the next
//! 50 rows before it gets to its end. With no search text, the rows are in groups by the day
//! that the user last opened or changed them. ↑ and ↓ move the selection and Enter opens it;
//! they are the keys of the search field, which this window catches before the field gets
//! them. Esc, or a click outside the panel, closes the window.

use std::{
    ops::Range,
    time::{Duration, SystemTime},
};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, HighlightStyle, MouseButton, Pixels,
    ScrollStrategy, SharedString, StyledText, Subscription, Task, TestSupportExt as _,
    UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    base::input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp},
    component::{
        Sizable as _,
        button::{Button, ButtonRounded, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, relative, uniform_list,
};
use jiff::{Timestamp, tz::TimeZone};
use mind_core::{
    DateField, DateRange, Direction, Page, PageCursor, PageId, PageOrder, PageQuery, PageRow,
    PagesService, PeopleService, Person, PersonId,
};

use crate::theme::{
    LINE_UI, MENU_WIDTH, MODAL_HEIGHT, MODAL_WIDTH, Palette, RADIUS_FULL, RADIUS_LARGE,
    RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_2XL, SPACE_L, SPACE_XL, SPACE_XS, TEXT_BODY,
    TEXT_PREVIEW_TITLE, TEXT_SMALL, TOP_BAR_HEIGHT, Theme, WEIGHT_BOLD, WEIGHT_MEDIUM,
    modal_shadow,
};

/// The height of the search field at the top of the panel.
const FIELD_HEIGHT: Pixels = px(52.);

/// The number of paragraphs that the preview shows. More do not fit in the panel.
const PREVIEW_PARAGRAPHS: usize = 30;

/// The list asks for the next batch when the last row on the screen is this near its end.
const LOAD_AHEAD: usize = 20;

/// What the window tells the main window.
#[derive(Debug, Clone)]
pub enum SearchEvent {
    /// Show this page in the new tab.
    Open(Page),
    /// Make a new page and show it in the new tab.
    CreatePage,
    /// Close the window and keep the empty tab.
    Close,
}

/// One item of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    /// The "New page" row at the top.
    NewPage,
    /// The name of a group of rows, such as "Today".
    Header(&'static str),
    /// The row of `rows[index]`.
    Row(usize),
}

/// A choice of the Date filter: pages changed since this time. The Library uses it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateChoice {
    Today,
    LastWeek,
    LastMonth,
}

impl DateChoice {
    pub(crate) const ALL: [DateChoice; 3] = [Self::Today, Self::LastWeek, Self::LastMonth];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::LastWeek => "Last 7 days",
            Self::LastMonth => "Last 30 days",
        }
    }

    /// The start of the range, from the start of today in the time zone of the Mac.
    pub(crate) fn since(self, today: SystemTime) -> SystemTime {
        let days = match self {
            Self::Today => 0,
            Self::LastWeek => 6,
            Self::LastMonth => 29,
        };
        today - DAY * days
    }
}

/// The choices of the Sort filter, in the order of its menu, with their labels.
const SORTS: [(PageOrder, &str); 7] = [
    (PageOrder::BestMatch, "Best match"),
    (PageOrder::Title(Direction::Ascending), "Title: A to Z"),
    (PageOrder::Title(Direction::Descending), "Title: Z to A"),
    (
        PageOrder::Edited(Direction::Descending),
        "Last edited: Newest first",
    ),
    (
        PageOrder::Edited(Direction::Ascending),
        "Last edited: Oldest first",
    ),
    (
        PageOrder::Created(Direction::Descending),
        "Created: Newest first",
    ),
    (
        PageOrder::Created(Direction::Ascending),
        "Created: Oldest first",
    ),
];

/// One day. A day with a change of daylight saving time is an hour longer or shorter, thus a
/// page near midnight on that day can go into the group next to its own.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The search window.
pub struct SearchWindow {
    /// The pages service, to find the pages and to read the previews.
    pages: PagesService,
    /// The search field.
    input: Entity<InputState>,
    /// The last query sent to the database. Its text is the text of the field.
    query: PageQuery,
    /// The choice of the Date filter. The query gets its range when it is sent, thus "Today"
    /// is today also after midnight.
    date: Option<DateChoice>,
    /// The rows that the database returned for the query, in its order.
    rows: Vec<PageRow>,
    /// The items of the list: the "New page" row, the group names, and the rows.
    items: Vec<Item>,
    /// The cursor of the next batch, while more rows match.
    next: Option<PageCursor>,
    /// The query or the next batch that the database is doing. To drop it cancels it, thus an
    /// answer for an old query never shows.
    loading: Option<Task<()>>,
    /// The index of the selected item. It is never a group name.
    selected: usize,
    /// The scroll position of the list.
    scroll: UniformListScrollHandle,
    /// The people, for the Created by filter.
    people: Vec<Person>,
    /// The page of the preview and its first paragraphs.
    preview: Option<(PageId, Vec<String>)>,
    /// The load of the preview. To drop it cancels it.
    _preview_loading: Option<Task<()>>,
    /// The listener for changes of the search text.
    _input_events: Subscription,
}

impl SearchWindow {
    /// Makes the window with `hint` in its empty field, focuses the field, and asks the database
    /// for the recent pages.
    pub fn new(
        pages: PagesService,
        people: &PeopleService,
        hint: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        input.update(cx, |input, cx| input.focus(window, cx));
        let input_events = cx.subscribe(&input, |this, input, event, cx| {
            if let InputEvent::Change = event {
                this.query.text = input.read(cx).value().to_string();
                this.search(cx);
            }
        });
        let everyone = people.list();
        cx.spawn(async move |this, cx| match everyone.await {
            Ok(everyone) => {
                let _ = this.update(cx, |this, cx| {
                    this.people = everyone;
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the people did not load: {error}"),
        })
        .detach();
        let mut this = Self {
            pages,
            input,
            query: PageQuery::default(),
            date: None,
            rows: Vec::new(),
            items: vec![Item::NewPage],
            next: None,
            loading: None,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            people: Vec::new(),
            preview: None,
            _preview_loading: None,
            _input_events: input_events,
        };
        this.search(cx);
        this
    }

    /// Sends the query again from its first row. The list keeps the old rows until the new
    /// rows come, thus it does not flash while the user types.
    fn search(&mut self, cx: &mut Context<Self>) {
        let mut query = self.query.clone();
        query.date = self.date.map(|choice| DateRange {
            field: DateField::Edited,
            from: choice.since(start_of_today()),
            to: None,
        });
        let batch = self.pages.find(query, None);
        self.loading = Some(cx.spawn(async move |this, cx| match batch.await {
            Ok(batch) => {
                let _ = this.update(cx, |this, cx| {
                    this.loading = None;
                    this.rows = batch.rows;
                    this.next = batch.next;
                    this.group();
                    // As in Notion, the first page is selected, thus Enter opens the best
                    // match at once.
                    let first = this
                        .items
                        .iter()
                        .position(|item| matches!(item, Item::Row(_)));
                    this.select(first.unwrap_or(0), cx);
                    this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                });
            }
            Err(error) => eprintln!("mind: the search failed: {error}"),
        }));
    }

    /// Asks the database for the next batch, when more rows match and no answer is on the way.
    fn load_more(&mut self, cx: &mut Context<Self>) {
        let (Some(next), None) = (self.next, &self.loading) else {
            return;
        };
        let mut query = self.query.clone();
        query.date = self.date.map(|choice| DateRange {
            field: DateField::Edited,
            from: choice.since(start_of_today()),
            to: None,
        });
        let batch = self.pages.find(query, Some(next));
        self.loading = Some(cx.spawn(async move |this, cx| match batch.await {
            Ok(batch) => {
                let _ = this.update(cx, |this, cx| {
                    this.loading = None;
                    this.rows.extend(batch.rows);
                    this.next = batch.next;
                    this.group();
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the next rows did not load: {error}"),
        }));
    }

    /// Makes the items from the rows. With no search text and the default order, the rows go
    /// in groups by the day that the user last opened or changed them, as in Notion.
    fn group(&mut self) {
        self.items.clear();
        self.items.push(Item::NewPage);
        let grouped = self.query.text.trim().is_empty() && self.query.order == PageOrder::BestMatch;
        let today = start_of_today();
        let mut last = None;
        for (index, row) in self.rows.iter().enumerate() {
            if grouped {
                let group = group_of(row.last_visit(), today);
                if last != Some(group) {
                    self.items.push(Item::Header(group));
                    last = Some(group);
                }
            }
            self.items.push(Item::Row(index));
        }
    }

    /// Selects the item at `index`, scrolls the list to it, and loads its preview.
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        // A pointer move is checked against the rows of the last frame, thus it can name a row
        // that a new search took away. Only "New page" and the pages can be selected.
        if !matches!(self.items.get(index), Some(Item::NewPage | Item::Row(_))) {
            return;
        }
        self.selected = index;
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        if let Some(Item::Row(row)) = self.items.get(index) {
            let id = self.rows[*row].page().id();
            if self.preview.as_ref().map(|(shown, _)| *shown) != Some(id) {
                let lines = self.pages.preview(id, PREVIEW_PARAGRAPHS);
                self._preview_loading = Some(cx.spawn(async move |this, cx| {
                    if let Ok(lines) = lines.await {
                        let _ = this.update(cx, |this, cx| {
                            this.preview = Some((id, lines));
                            cx.notify();
                        });
                    }
                }));
            }
        }
        cx.notify();
    }

    /// Moves the selection by `step` items, over the group names. It stops at the ends.
    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let mut index = self.selected as isize;
        loop {
            index += step;
            match self.items.get(index.max(0) as usize) {
                _ if index < 0 => return,
                None => return,
                Some(Item::Header(_)) => continue,
                Some(_) => break,
            }
        }
        self.select(index as usize, cx);
    }

    /// Opens the item at `index`: the page in the new tab, or a new page.
    fn confirm(&mut self, index: usize, cx: &mut Context<Self>) {
        match self.items.get(index) {
            Some(Item::NewPage) => cx.emit(SearchEvent::CreatePage),
            Some(Item::Row(row)) => cx.emit(SearchEvent::Open(self.rows[*row].page().clone())),
            Some(Item::Header(_)) | None => {}
        }
    }

    /// Changes the query with `change`, sends it, and gives the focus back to the field. The
    /// menus of the filters call it.
    fn refine(
        this: &WeakEntity<Self>,
        window: &mut Window,
        cx: &mut App,
        change: impl FnOnce(&mut Self),
    ) {
        let _ = this.update(cx, |this, cx| {
            change(this);
            this.search(cx);
            this.input.update(cx, |input, cx| input.focus(window, cx));
        });
    }
}

/// Returns the name of the group of a page that the user last opened or changed at `time`.
fn group_of(time: SystemTime, today: SystemTime) -> &'static str {
    match time {
        time if time >= today => "Today",
        time if time >= today - DAY => "Yesterday",
        time if time >= today - DAY * 7 => "Past week",
        time if time >= today - DAY * 30 => "Past 30 days",
        _ => "Older",
    }
}

/// The start of today in the time zone of the Mac.
pub(crate) fn start_of_today() -> SystemTime {
    Timestamp::now()
        .to_zoned_datetime(TimeZone::system())
        .start_of_day()
        .ok()
        .and_then(|start| SystemTime::try_from(start.timestamp()).ok())
        .unwrap_or_else(SystemTime::now)
}

// Lets the main window listen for `SearchEvent`.
impl EventEmitter<SearchEvent> for SearchWindow {}

impl Render for SearchWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .id("search-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .bg(palette.modal_backdrop)
            // As a spotlight, the panel sits in the upper part of the window.
            .pt(TOP_BAR_HEIGHT + SPACE_XL)
            .px(TOP_BAR_HEIGHT)
            .pb(TOP_BAR_HEIGHT)
            // Stops hover and clicks from reaching the window below.
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(SearchEvent::Close)),
            )
            .child(
                div()
                    .id("search-window")
                    .w(MODAL_WIDTH)
                    .h(MODAL_HEIGHT)
                    // In a small window, the panel gets smaller to fit in the margin.
                    .max_w(relative(1.))
                    .max_h(relative(1.))
                    .flex()
                    .flex_col()
                    .rounded(RADIUS_LARGE)
                    .overflow_hidden()
                    .bg(palette.bg_elevated)
                    .border_1()
                    .border_color(palette.divider)
                    .shadow(modal_shadow())
                    // The field has these keys. The window catches them first, thus ↑ and ↓
                    // move in the list and not in the field.
                    .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                        cx.stop_propagation();
                        this.move_selection(-1, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                        cx.stop_propagation();
                        this.move_selection(1, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &Enter, _, cx| {
                        cx.stop_propagation();
                        this.confirm(this.selected, cx);
                    }))
                    .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                        cx.stop_propagation();
                        cx.emit(SearchEvent::Close);
                    }))
                    // A click in the panel must not reach the backdrop, which closes it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(self.field(palette))
                    .child(self.filters(palette, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .border_t_1()
                            .border_color(palette.divider)
                            .child(self.list(cx))
                            .child(self.preview(palette)),
                    )
                    .test_support(),
            )
    }
}

impl SearchWindow {
    /// The search field with its icon.
    fn field(&self, palette: &Palette) -> impl IntoElement {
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
                    .child(self.input.clone())
                    .test_support(),
            )
    }

    /// The row of filters under the field: Sort, Created by, and Date. A filter that is set
    /// shows its value in blue, as in Notion.
    fn filters(&self, palette: &'static Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let sort = SORTS
            .iter()
            .find(|(order, _)| *order == self.query.order)
            .map_or("Best match", |(_, label)| label);
        let sort_label = match self.query.order {
            PageOrder::BestMatch => "Sort".to_owned(),
            _ => format!("Sort: {sort}"),
        };
        let person = self
            .query
            .created_by
            .and_then(|id| self.people.iter().find(|person| person.id() == id));
        let person_label = person.map_or("Created by".to_owned(), |person| {
            format!("Created by: {}", name_of(person))
        });
        let date_label = self
            .date
            .map_or("Date".to_owned(), |date| format!("Date: {}", date.label()));

        let sort_menu = {
            let view = view.clone();
            let current = self.query.order;
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                SORTS
                    .iter()
                    .fold(menu.min_w(MENU_WIDTH), |menu, &(order, label)| {
                        let view = view.clone();
                        menu.item(
                            PopupMenuItem::new(label)
                                .checked(order == current)
                                .on_click(move |_, window, cx| {
                                    Self::refine(&view, window, cx, |this| {
                                        this.query.order = order
                                    });
                                }),
                        )
                    })
            }
        };
        let person_menu = {
            let view = view.clone();
            let current = self.query.created_by;
            let everyone: Vec<(PersonId, String)> = self
                .people
                .iter()
                .map(|person| (person.id(), name_of(person)))
                .collect();
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                everyone
                    .iter()
                    .fold(menu.min_w(MENU_WIDTH), |menu, (id, name)| {
                        let (view, id) = (view.clone(), *id);
                        let checked = current == Some(id);
                        menu.item(PopupMenuItem::new(name.clone()).checked(checked).on_click(
                            // A click on the selected person clears the filter.
                            move |_, window, cx| {
                                Self::refine(&view, window, cx, |this| {
                                    this.query.created_by = (!checked).then_some(id);
                                });
                            },
                        ))
                    })
            }
        };
        let date_menu = {
            let current = self.date;
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                DateChoice::ALL
                    .iter()
                    .fold(menu.min_w(MENU_WIDTH), |menu, &choice| {
                        let view = view.clone();
                        let checked = current == Some(choice);
                        menu.item(
                            PopupMenuItem::new(choice.label())
                                .checked(checked)
                                .on_click(move |_, window, cx| {
                                    Self::refine(&view, window, cx, |this| {
                                        this.date = (!checked).then_some(choice);
                                    });
                                }),
                        )
                    })
            }
        };
        div()
            .flex_none()
            // The filters are boxes, thus their edges line up with the edges of the rows below.
            .px(SPACE)
            .pb(SPACE)
            .flex()
            .items_center()
            .gap(SPACE)
            .child(
                filter("filter-sort", IconName::ArrowUpDown, sort_label, palette)
                    .when(self.query.order != PageOrder::BestMatch, |button| {
                        button.text_color(palette.accent)
                    })
                    .dropdown_menu(sort_menu),
            )
            .child(
                filter(
                    "filter-created-by",
                    IconName::CircleUser,
                    person_label,
                    palette,
                )
                .when(person.is_some(), |button| button.text_color(palette.accent))
                .dropdown_menu(person_menu),
            )
            .child(
                filter("filter-date", IconName::Calendar, date_label, palette)
                    .when(self.date.is_some(), |button| {
                        button.text_color(palette.accent)
                    })
                    .dropdown_menu(date_menu),
            )
    }

    /// The list on the left: "New page", then the pages.
    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            // `relative` lets the "No results" text sit on top of the list.
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                uniform_list(
                    "search-items",
                    self.items.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        if range.end + LOAD_AHEAD >= this.items.len() {
                            this.load_more(cx);
                        }
                        this.item_elements(range, cx)
                    }),
                )
                .track_scroll(&self.scroll)
                .flex_1()
                .px(SPACE)
                .py(SPACE_XS),
            )
            .when(
                self.rows.is_empty()
                    && self.loading.is_none()
                    && !self.query.text.trim().is_empty(),
                |list| {
                    list.child(
                        div()
                            .absolute()
                            .w_full()
                            .top(SPACE_2XL)
                            .flex()
                            .justify_center()
                            .text_color(Theme::global(cx).palette().content_tertiary)
                            .child("No results"),
                    )
                },
            )
    }

    /// Makes the items in `range`. The list calls it only for the items on the screen.
    fn item_elements(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = Theme::global(cx).palette();
        range
            .map(|index| {
                let item = self.items[index];
                if let Item::Header(name) = item {
                    return div()
                        .h(ROW_HEIGHT)
                        .px(SPACE)
                        .pt(SPACE)
                        .flex()
                        .items_center()
                        .text_size(TEXT_SMALL)
                        .font_weight(WEIGHT_MEDIUM)
                        .text_color(palette.content_secondary)
                        .child(name)
                        .into_any_element();
                }
                let (icon, title, label): (IconName, AnyElement, String) = match item {
                    Item::Row(row) => {
                        let row = &self.rows[row];
                        let label = match row.page().title() {
                            "" => "Untitled".to_owned(),
                            title => title.to_owned(),
                        };
                        (IconName::FileText, title_text(row, palette), label)
                    }
                    _ => (
                        IconName::Plus,
                        "New page".into_any_element(),
                        "New page".to_owned(),
                    ),
                };
                div()
                    .id(("search-item", index as u64))
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .gap(SPACE)
                    .rounded(RADIUS_SMALL)
                    .cursor_pointer()
                    .when(index == self.selected, |this| this.bg(palette.bg_hover))
                    // A move of the pointer selects the row. A scroll under a still pointer
                    // does not, thus the keys keep their selection.
                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
                        if this.selected != index {
                            this.select(index, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.confirm(index, cx)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_BODY)
                            .text_color(palette.content_secondary)
                            .child(icon),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .test_support()
                    // The tests read the title of a row from its label.
                    .aria_label(label)
                    .into_any_element()
            })
            .collect()
    }

    /// The preview of the selected page on the right: its title and its first paragraphs.
    fn preview(&self, palette: &Palette) -> AnyElement {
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
        let Some(Item::Row(row)) = self.items.get(self.selected) else {
            return pane.into_any_element();
        };
        let page = self.rows[*row].page();
        let lines = match &self.preview {
            Some((id, lines)) if *id == page.id() => lines.as_slice(),
            _ => &[],
        };
        let title = match page.title() {
            "" => "Untitled",
            title => title,
        };
        pane.child(
            div()
                .pb(SPACE)
                .text_size(TEXT_PREVIEW_TITLE)
                .font_weight(WEIGHT_BOLD)
                .text_color(if page.title().is_empty() {
                    palette.content_tertiary
                } else {
                    palette.content_primary
                })
                .child(title.to_owned()),
        )
        .children(lines.iter().map(|line| {
            div()
                // A line keeps the height of its wrapped text. Without `flex_none`, the column
                // makes the lines shorter to fit, and they draw over each other.
                .flex_none()
                .min_h(LINE_UI)
                .text_size(TEXT_SMALL)
                .line_height(LINE_UI)
                .text_color(palette.content_secondary)
                .child(line.clone())
        }))
        .test_support()
        .aria_label(title.to_owned())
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

/// The title of a row, with the letters that match the search text in bold.
pub(crate) fn title_text(row: &PageRow, palette: &Palette) -> AnyElement {
    let title = row.page().title();
    if title.is_empty() {
        return div()
            .text_color(palette.content_tertiary)
            .child("Untitled")
            .into_any_element();
    }
    let bold = HighlightStyle {
        font_weight: Some(WEIGHT_BOLD),
        color: Some(palette.content_primary.into()),
        ..HighlightStyle::default()
    };
    StyledText::new(SharedString::from(title.to_owned()))
        .with_highlights(row.highlights().iter().map(|range| (range.clone(), bold)))
        .into_any_element()
}

/// The name that the menus show for a person. A person with no name yet is "You", because
/// Mind has one user.
pub(crate) fn name_of(person: &Person) -> String {
    match person.name() {
        "" => "You".to_owned(),
        name => name.to_owned(),
    }
}
