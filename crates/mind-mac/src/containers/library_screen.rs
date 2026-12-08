//! What: the Library screen, which a tab shows after a click on "View all" in the sidebar. It
//! has the title "Library", a blue "Create page" button, the tabs Recents, Favorites, and
//! Private, a search field with Sort and Filter, and a table of the notes of the selected tab.
//! Why: as in Notion, the sidebar shows only some of the notes. The Library is the place to
//! find all of them.
//! How: a view in the tab, in place of a note. It keeps the query and the rows, and gives them
//! to the components that draw the title, the tabs, the toolbar, and the table. All of them are
//! in one column with the same left and right edges. The table asks the database for its rows
//! with the same query as the search window: 50 rows at a time, on the database thread, and the
//! next 50 before the user scrolls to the end. It draws only the rows on the screen. A click on
//! a row, and "Create page" when the database has made the note, ask the tabs to open the note
//! in this tab.

use std::{ops::Range, rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, ScrollStrategy, Subscription, Task,
    TestSupportExt as _, UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    component::scroll::{Scrollbar, ScrollbarMode},
    div,
    prelude::*,
    uniform_list,
};
use mind_core::{
    DateField, DateRange, Direction, Page, PageCursor, PageOrder, PageQuery, PageRow, PagesService,
    Person, PersonId,
};

use crate::{
    components::{
        library_table::{LibraryTable, TableBody, library_row},
        library_toolbar::{LibraryTitle, LibraryToolbar, SectionTab, SectionTabs},
        page_filters::{DateChoice, people_choices, start_of_today},
        scroll_fades::scroll_fades,
    },
    services::library::Library,
    theme::{PAGE_WIDTH, SPACE_2XL, SPACE_L, Theme},
};

/// The table asks for the next batch when the last row on the screen is this near its end.
const LOAD_AHEAD: usize = 20;

/// The order of the table before the user picks one: the last change first, as in Notion.
/// While the user searches, the best matches come first.
const DEFAULT_ORDER: PageOrder = PageOrder::Edited(Direction::Descending);

/// What the Library screen asks the tabs to do.
#[derive(Debug, Clone)]
pub enum LibraryScreenEvent {
    /// Show the note in this tab, in place of the Library.
    Open(Page),
}

/// A tab of the Library: which notes the table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// The notes that a tab showed, the last one first.
    Recents,
    /// The favourite notes.
    Favorites,
    /// All the notes. They are all private, because no other person can see them.
    Private,
}

impl Section {
    const ALL: [Self; 3] = [Self::Recents, Self::Favorites, Self::Private];

    fn label(self) -> &'static str {
        match self {
            Self::Recents => "Recents",
            Self::Favorites => "Favorites",
            Self::Private => "Private",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Recents => IconName::Clock,
            Self::Favorites => IconName::Star,
            Self::Private => IconName::Lock,
        }
    }

    /// The text of the table when it has no rows and no search or filter is set.
    fn empty(self) -> &'static str {
        match self {
            Self::Recents => "The pages that you open show here.",
            Self::Favorites => "Add a page to Favorites from its menu in the sidebar.",
            Self::Private => "No pages yet.",
        }
    }
}

/// The Library screen.
pub struct LibraryScreen {
    /// The pages service, to find the notes.
    pages: PagesService,
    /// The notes of the app, to make a new note.
    library: Entity<Library>,
    /// The selected tab.
    section: Section,
    /// The text of the search field.
    search: Entity<InputState>,
    /// The order that the user picked in Sort, or `None` for the default order. Recents
    /// always shows the last open first.
    order: Option<PageOrder>,
    /// The choice of the Date filter. The query gets its range when it is sent, thus "Today"
    /// is today also after midnight.
    date: Option<DateChoice>,
    /// The choice of the Created by filter.
    created_by: Option<PersonId>,
    /// The people, for the Created by filter.
    people: Vec<Person>,
    /// The rows that the database returned, in the order of the query.
    rows: Vec<PageRow>,
    /// The cursor of the next batch, while more rows match.
    next: Option<PageCursor>,
    /// The query or the next batch that the database is doing. To drop it cancels it, thus an
    /// answer for an old query never shows.
    loading: Option<Task<()>>,
    /// The scroll position of the table. The table and its scrollbar share it.
    scroll: UniformListScrollHandle,
    /// The listener for changes of the search text.
    _search_events: Subscription,
    /// Asks for the rows again when a note changes, such as a rename in the sidebar.
    _library: Subscription,
}

impl LibraryScreen {
    /// Makes the screen of the notes in `library`. It shows all the notes first, because the
    /// user comes from "View all".
    pub fn new(library: Entity<Library>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pages = library.read(cx).pages_service().clone();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search pages"));
        let search_events = cx.subscribe(&search, |this, _, event, cx| {
            if let InputEvent::Change = event {
                this.find(cx);
            }
        });
        // shortcut: each change of a note asks for the first batch again, thus rows after the
        // first 50 load again as the user scrolls; update the rows in place if this shows.
        let observer = cx.observe(&library, |this, _, cx| this.find(cx));
        let everyone = library.read(cx).people_service().list();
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
            library,
            section: Section::Private,
            search,
            order: None,
            date: None,
            created_by: None,
            people: Vec::new(),
            rows: Vec::new(),
            next: None,
            loading: None,
            scroll: UniformListScrollHandle::new(),
            _search_events: search_events,
            _library: observer,
        };
        this.find(cx);
        this
    }

    /// The query of the selected tab, the search text, Sort, and the filters.
    fn query(&self, cx: &App) -> PageQuery {
        let text = self.search.read(cx).value().to_string();
        PageQuery {
            order: match (self.section, self.order) {
                (Section::Recents, _) => PageOrder::RecentlyOpened,
                (_, Some(order)) => order,
                (_, None) if text.trim().is_empty() => DEFAULT_ORDER,
                (_, None) => PageOrder::BestMatch,
            },
            text,
            date: self.date.map(|choice| DateRange {
                field: DateField::Edited,
                from: choice.since(start_of_today()),
                to: None,
            }),
            created_by: self.created_by,
            favourites_only: self.section == Section::Favorites,
        }
    }

    /// Asks the database for the rows again, from the first one. The table keeps the old rows
    /// until the new rows come, thus it does not flash while the user types.
    fn find(&mut self, cx: &mut Context<Self>) {
        let batch = self.pages.find(self.query(cx), None);
        self.loading = Some(cx.spawn(async move |this, cx| match batch.await {
            Ok(batch) => {
                let _ = this.update(cx, |this, cx| {
                    this.loading = None;
                    this.rows = batch.rows;
                    this.next = batch.next;
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the pages did not load: {error}"),
        }));
    }

    /// Asks the database for the next batch, when more rows match and no answer is on the way.
    fn load_more(&mut self, cx: &mut Context<Self>) {
        let (Some(next), None) = (self.next, &self.loading) else {
            return;
        };
        let batch = self.pages.find(self.query(cx), Some(next));
        self.loading = Some(cx.spawn(async move |this, cx| match batch.await {
            Ok(batch) => {
                let _ = this.update(cx, |this, cx| {
                    this.loading = None;
                    this.rows.extend(batch.rows);
                    this.next = batch.next;
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the next pages did not load: {error}"),
        }));
    }

    /// Changes the query with `change`, asks for the rows again, and scrolls to the top. The
    /// tabs and the menus call it.
    fn refine(this: &WeakEntity<Self>, cx: &mut App, change: impl FnOnce(&mut Self)) {
        let _ = this.update(cx, |this, cx| {
            change(this);
            this.scroll.scroll_to_item(0, ScrollStrategy::Top);
            this.find(cx);
            cx.notify();
        });
    }

    /// Makes a new note. When the database has made it, the note opens in this tab.
    fn create_page(&mut self, cx: &mut Context<Self>) {
        let screen = cx.entity().downgrade();
        self.library.update(cx, |library, cx| {
            library.create(cx, move |page, cx| {
                let _ = screen.update(cx, |_, cx| cx.emit(LibraryScreenEvent::Open(page)));
            });
        });
    }

    /// Makes the rows in `range`. The table calls it only for the rows on the screen.
    fn row_elements(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = Theme::global(cx).palette();
        let now = SystemTime::now();
        let view = cx.entity().downgrade();
        self.rows[range.clone()]
            .iter()
            .zip(range)
            .map(|(row, index)| {
                let (view, page) = (view.clone(), row.page().clone());
                library_row(
                    row,
                    index,
                    now,
                    palette,
                    Rc::new(move |_, cx| {
                        let _ = view.update(cx, |_, cx| {
                            cx.emit(LibraryScreenEvent::Open(page.clone()));
                        });
                    }),
                )
            })
            .collect()
    }

    /// The tabs Recents, Favorites, and Private.
    fn section_tabs(&self, cx: &mut Context<Self>) -> SectionTabs {
        let view = cx.entity().downgrade();
        SectionTabs {
            tabs: Section::ALL
                .into_iter()
                .map(|section| {
                    let view = view.clone();
                    SectionTab {
                        label: section.label(),
                        icon: section.icon(),
                        selected: section == self.section,
                        on_select: Rc::new(move |_, cx| {
                            Self::refine(&view, cx, |this| this.section = section);
                        }),
                    }
                })
                .collect(),
        }
    }

    /// The search field, Sort, and Filter. A pick in a menu changes the query.
    fn toolbar(&self, cx: &mut Context<Self>) -> LibraryToolbar {
        let view = cx.entity().downgrade();
        let (sort, date, created_by) = (view.clone(), view.clone(), view);
        LibraryToolbar {
            search: self.search.clone(),
            order: self.query(cx).order,
            picked_order: self.order,
            recents: self.section == Section::Recents,
            date: self.date,
            created_by: self.created_by,
            people: people_choices(&self.people),
            on_sort: Rc::new(move |order, _, cx| {
                Self::refine(&sort, cx, |this| this.order = Some(order));
            }),
            on_date: Rc::new(move |choice, _, cx| {
                Self::refine(&date, cx, |this| this.date = choice);
            }),
            on_created_by: Rc::new(move |person, _, cx| {
                Self::refine(&created_by, cx, |this| this.created_by = person);
            }),
        }
    }

    /// The table: its header, and its rows or a line of text when it has no rows.
    fn table(&self, cx: &mut Context<Self>) -> LibraryTable {
        let order = self.query(cx).order;
        let view = cx.entity().downgrade();
        let palette = Theme::global(cx).palette();
        let body = if !self.rows.is_empty() {
            TableBody::Rows(
                div()
                    .size_full()
                    .relative()
                    .child(
                        // `processor` lets the table call `row_elements` on this view when it draws.
                        uniform_list(
                            "library-rows",
                            self.rows.len(),
                            cx.processor(|this, range: Range<usize>, _, cx| {
                                if range.end + LOAD_AHEAD >= this.rows.len() {
                                    this.load_more(cx);
                                }
                                this.row_elements(range, cx)
                            }),
                        )
                        .track_scroll(&self.scroll)
                        .size_full()
                        // Space after the last row, thus it does not touch the window edge.
                        .pb(SPACE_2XL),
                    )
                    .child(scroll_fades(&self.scroll, palette.bg_base))
                    .into_any_element(),
                Scrollbar::vertical(&self.scroll)
                    .mode(ScrollbarMode::Hover)
                    .into_any_element(),
            )
        } else if self.loading.is_some() {
            // While the first answer is on the way, the table is empty and shows no text.
            TableBody::Loading
        } else if !self.search.read(cx).value().trim().is_empty()
            || self.date.is_some()
            || self.created_by.is_some()
        {
            TableBody::Empty("No results")
        } else {
            TableBody::Empty(self.section.empty())
        };
        LibraryTable {
            order,
            sortable: self.section != Section::Recents,
            on_sort: Rc::new(move |column, _, cx| {
                Self::refine(&view, cx, |this| {
                    this.order = Some(column.order(column.next(order)));
                });
            }),
            body,
        }
    }
}

// Lets the tabs listen for `LibraryScreenEvent`.
impl EventEmitter<LibraryScreenEvent> for LibraryScreen {}

impl Render for LibraryScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The theme can have changed since the last render.
        self.search
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let create = cx.entity().downgrade();
        div()
            .id("library-screen")
            .size_full()
            .flex()
            .justify_center()
            .px(SPACE_2XL)
            .pt(SPACE_2XL)
            .child(
                div()
                    .flex_1()
                    .max_w(PAGE_WIDTH)
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(SPACE_L)
                    .child(LibraryTitle {
                        on_create_page: Rc::new(move |_, cx| {
                            let _ = create.update(cx, |this, cx| this.create_page(cx));
                        }),
                    })
                    .child(self.section_tabs(cx))
                    .child(self.toolbar(cx))
                    .child(self.table(cx)),
            )
            .test_support()
    }
}
