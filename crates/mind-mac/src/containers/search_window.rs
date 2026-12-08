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

use std::{ops::Range, rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, MouseButton, ScrollStrategy, Subscription,
    Task, TestSupportExt as _, UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    base::input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp},
    div,
    prelude::*,
    relative, uniform_list,
};
use mind_core::{
    DateField, DateRange, Page, PageCursor, PageId, PageOrder, PageQuery, PageRow, PagesService,
    PeopleService, Person,
};

use crate::{
    components::{
        page_filters::{DAY, DateChoice, name_of, people_choices, start_of_today, title_text},
        scroll_fades::scroll_fades,
        search_parts::{
            SearchField, SearchFilters, SearchItem, SearchPreview, group_header, search_item,
        },
    },
    theme::{
        MODAL_HEIGHT, MODAL_WIDTH, RADIUS_LARGE, SPACE, SPACE_2XL, SPACE_XL, SPACE_XS,
        TOP_BAR_HEIGHT, Theme, modal_shadow,
    },
};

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
    preview: Option<(PageId, Rc<[String]>)>,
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
                            this.preview = Some((id, lines.into()));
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
                    .child(SearchField {
                        input: self.input.clone(),
                    })
                    .child(self.filters(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .border_t_1()
                            .border_color(palette.divider)
                            .child(self.list(cx))
                            .child(self.preview()),
                    )
                    .test_support(),
            )
    }
}

impl SearchWindow {
    /// The row of filters under the field. Each pick changes the query and sends it again.
    fn filters(&self, cx: &mut Context<Self>) -> SearchFilters {
        let view = cx.entity().downgrade();
        let created_by = self.query.created_by.and_then(|id| {
            self.people
                .iter()
                .find(|person| person.id() == id)
                .map(|person| (id, name_of(person)))
        });
        SearchFilters {
            order: self.query.order,
            created_by,
            date: self.date,
            people: people_choices(&self.people),
            on_sort: Rc::new({
                let view = view.clone();
                move |order, window, cx| {
                    Self::refine(&view, window, cx, |this| this.query.order = order)
                }
            }),
            on_created_by: Rc::new({
                let view = view.clone();
                move |person, window, cx| {
                    Self::refine(&view, window, cx, |this| this.query.created_by = person)
                }
            }),
            on_date: Rc::new(move |date, window, cx| {
                Self::refine(&view, window, cx, |this| this.date = date)
            }),
        }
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
                .pt(SPACE_XS)
                // Space after the last item, thus it does not touch the bottom of the panel.
                .pb(SPACE),
            )
            .child(scroll_fades(
                &self.scroll,
                Theme::global(cx).palette().bg_elevated,
            ))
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
        let view = cx.entity().downgrade();
        range
            .map(|index| {
                let (icon, title, label): (IconName, AnyElement, String) = match self.items[index] {
                    Item::Header(name) => return group_header(name, palette),
                    Item::Row(row) => {
                        let row = &self.rows[row];
                        let label = match row.page().title() {
                            "" => "Untitled".to_owned(),
                            title => title.to_owned(),
                        };
                        (IconName::FileText, title_text(row, palette), label)
                    }
                    Item::NewPage => (
                        IconName::Plus,
                        "New page".into_any_element(),
                        "New page".to_owned(),
                    ),
                };
                let (hover, open) = (view.clone(), view.clone());
                search_item(
                    SearchItem {
                        index,
                        icon,
                        title,
                        label,
                        selected: index == self.selected,
                        on_hover: Rc::new(move |_, cx| {
                            let _ = hover.update(cx, |this, cx| {
                                if this.selected != index {
                                    this.select(index, cx);
                                }
                            });
                        }),
                        on_open: Rc::new(move |_, cx| {
                            let _ = open.update(cx, |this, cx| this.confirm(index, cx));
                        }),
                    },
                    palette,
                )
            })
            .collect()
    }

    /// The preview of the selected page: its title, and its first paragraphs once they load.
    fn preview(&self) -> SearchPreview {
        let page = match self.items.get(self.selected) {
            Some(Item::Row(row)) => {
                let page = self.rows[*row].page();
                let lines = match &self.preview {
                    Some((id, lines)) if *id == page.id() => lines.clone(),
                    _ => Rc::from([]),
                };
                Some((page.title().to_owned(), lines))
            }
            _ => None,
        };
        SearchPreview { page }
    }
}
