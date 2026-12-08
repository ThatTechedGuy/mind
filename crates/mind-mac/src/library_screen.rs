//! What: the Library screen, which a tab shows after a click on "View all" in the sidebar. It
//! has the title "Library", a blue "Create page" button, the tabs Recents, Favorites, and
//! Private, a search field with Sort and Filter, and a table of the notes of the selected tab.
//! Why: as in Notion, the sidebar shows only some of the notes. The Library is the place to
//! find all of them.
//! How: a view in the tab, in place of a note. All its parts are in one column with the same
//! left and right edges. A part with a box, such as a button, a field, or a row, puts its box on
//! the edges, and a part with only text, such as the title, puts its text one space in, where
//! the text in the boxes is. The table asks the store for its rows with the same query as the
//! search window: 50 rows at a time, on the store thread, and the next 50 before the user
//! scrolls to the end. It draws only the rows on the screen. A click on a row, and "Create
//! page" when the store has made the note, ask the page area to open the note in this tab.

use std::{ops::Range, time::SystemTime};

use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, Entity, EventEmitter, Pixels, Rgba, ScrollStrategy,
    SharedString, Stateful, Subscription, Task, TestSupportExt as _, UniformListScrollHandle,
    WeakEntity, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    component::{
        button::{Button, ButtonRounded, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        scroll::{Scrollbar, ScrollbarMode},
    },
    div,
    prelude::*,
    px, uniform_list,
};
use mind_core::{
    DateField, DateRange, Direction, Page, PageCursor, PageOrder, PageQuery, PageRow, Person,
    PersonId, Store, notes, people,
};

use crate::{
    library::Library,
    page::header::time_ago,
    search_window::{DateChoice, name_of, start_of_today, title_text},
    theme::{
        CONTROL_HEIGHT, ICON_SIZE, LINE_HEADING, MENU_WIDTH, PAGE_WIDTH, Palette, RADIUS_FULL,
        RADIUS_SMALL, SPACE, SPACE_2XL, SPACE_IN_BORDER, SPACE_L, SPACE_XS, TABLE_ROW_HEIGHT,
        TEXT_BODY, TEXT_HEADING, Theme, WEIGHT_BOLD, WEIGHT_MEDIUM, WEIGHT_REGULAR,
    },
};

/// The width of each date column of the table.
const DATE_WIDTH: Pixels = px(160.);

/// The table asks for the next batch when the last row on the screen is this near its end.
const LOAD_AHEAD: usize = 20;

/// The order of the table before the user picks one: the last change first, as in Notion.
/// While the user searches, the best matches come first.
const DEFAULT_ORDER: PageOrder = PageOrder::Edited(Direction::Descending);

/// The choices of Sort, in the order of its menu, with their labels.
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

/// A column of the table. A click on its header sorts the table by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Title,
    Edited,
    Created,
}

impl Column {
    /// The order by this column in `direction`.
    fn order(self, direction: Direction) -> PageOrder {
        match self {
            Self::Title => PageOrder::Title(direction),
            Self::Edited => PageOrder::Edited(direction),
            Self::Created => PageOrder::Created(direction),
        }
    }

    /// The direction of the order when this column is sorted again, or for the first time: A
    /// to Z for titles, and the newest first for times.
    fn next(self, order: PageOrder) -> Direction {
        match order {
            _ if order == self.order(Direction::Ascending) => Direction::Descending,
            _ if order == self.order(Direction::Descending) => Direction::Ascending,
            _ if self == Self::Title => Direction::Ascending,
            _ => Direction::Descending,
        }
    }
}

/// The icon of the Library: books on a shelf. The sidebar row and the tab of the Library show it.
pub const LIBRARY_ICON: IconName = IconName::LibraryBig;

/// What the Library screen asks the page area to do.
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
    /// The store, to find the notes.
    store: Store,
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
    /// The rows that the store returned, in the order of the query.
    rows: Vec<PageRow>,
    /// The cursor of the next batch, while more rows match.
    next: Option<PageCursor>,
    /// The query or the next batch that the store is doing. To drop it cancels it, thus an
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
        let store = library.read(cx).store().clone();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search pages"));
        let search_events = cx.subscribe(&search, |this, _, event, cx| {
            if let InputEvent::Change = event {
                this.find(cx);
            }
        });
        // shortcut: each change of a note asks for the first batch again, thus rows after the
        // first 50 load again as the user scrolls; update the rows in place if this shows.
        let observer = cx.observe(&library, |this, _, cx| this.find(cx));
        let everyone = people::list(&store);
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
            store,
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

    /// Asks the store for the rows again, from the first one. The table keeps the old rows
    /// until the new rows come, thus it does not flash while the user types.
    fn find(&mut self, cx: &mut Context<Self>) {
        let batch = notes::find(&self.store, self.query(cx), None);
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

    /// Asks the store for the next batch, when more rows match and no answer is on the way.
    fn load_more(&mut self, cx: &mut Context<Self>) {
        let (Some(next), None) = (self.next, &self.loading) else {
            return;
        };
        let batch = notes::find(&self.store, self.query(cx), Some(next));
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

    /// Makes a new note. When the store has made it, the note opens in this tab.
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
        self.rows[range.clone()]
            .iter()
            .zip(range)
            .map(|(row, index)| {
                let page = row.page().clone();
                // The tests read the title of a row from its label.
                let label = match page.title() {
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
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(LibraryScreenEvent::Open(page.clone()));
                    }))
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
                            // `truncate` cuts a long title with "…" and keeps it on one line.
                            // The letters that match the search are bold.
                            .child(div().min_w_0().truncate().child(title_text(row, palette))),
                    )
                    .child(date(row.edited()))
                    .child(date(row.page().created()))
                    .test_support()
                    .aria_label(label)
                    .into_any_element()
            })
            .collect()
    }

    /// The title and the "Create page" button.
    fn title_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .px(SPACE)
                    .text_size(TEXT_HEADING)
                    .line_height(LINE_HEADING)
                    .font_weight(WEIGHT_BOLD)
                    .text_color(palette.content_primary)
                    .child("Library"),
            )
            .child(
                // As in Notion, the main command of the screen is a blue button.
                control("library-create-page")
                    .px(SPACE)
                    .bg(palette.accent)
                    .text_color(gpui_kit::white())
                    .font_weight(WEIGHT_MEDIUM)
                    .hover(|style| style.bg(palette.accent_hover))
                    .active(|style| style.bg(palette.accent_pressed))
                    .on_click(cx.listener(|screen, _, _, cx| screen.create_page(cx)))
                    .child("Create page")
                    .test_support(),
            )
    }

    /// The tabs Recents, Favorites, and Private, each with an icon. As in Notion, the selected
    /// tab is a round pill with a fill, and a tab under the pointer gets a paler fill.
    fn section_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let view = cx.entity().downgrade();
        div()
            .flex_none()
            .flex()
            .gap(SPACE_XS)
            .children(Section::ALL.into_iter().map(|section| {
                let selected = section == self.section;
                let view = view.clone();
                div()
                    .id(SharedString::from(format!(
                        "library-tab-{}",
                        section.label().to_lowercase()
                    )))
                    .h(CONTROL_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .gap(SPACE_XS)
                    .rounded(RADIUS_FULL)
                    .font_weight(WEIGHT_MEDIUM)
                    .cursor_pointer()
                    .map(|tab| {
                        if selected {
                            tab.bg(palette.bg_pressed)
                                .text_color(palette.content_primary)
                        } else {
                            tab.text_color(palette.content_secondary).hover(|style| {
                                style
                                    .bg(palette.bg_hover)
                                    .text_color(palette.content_primary)
                            })
                        }
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    .on_click(move |_, _, cx| {
                        Self::refine(&view, cx, |this| this.section = section);
                    })
                    // An icon takes the text size of its parent as its size.
                    .child(div().text_size(TEXT_BODY).child(section.icon()))
                    .child(section.label())
                    .test_support()
            }))
    }

    /// The search field, Sort, and Filter. Sort and Filter show their value in blue when it is
    /// set, as in Notion.
    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let view = cx.entity().downgrade();
        let recents = self.section == Section::Recents;
        let order = self.query(cx).order;
        let sort_label = match self.order {
            _ if recents => "Sort: Last opened".to_owned(),
            None => "Sort".to_owned(),
            Some(order) => SORTS
                .iter()
                .find(|(choice, _)| *choice == order)
                .map_or("Sort".to_owned(), |(_, label)| format!("Sort: {label}")),
        };
        let filters = usize::from(self.date.is_some()) + usize::from(self.created_by.is_some());
        let filter_label = match filters {
            0 => "Filter".to_owned(),
            count => format!("Filter: {count}"),
        };

        let sort_menu = {
            let view = view.clone();
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                SORTS
                    .iter()
                    .fold(menu.min_w(MENU_WIDTH), |menu, &(choice, label)| {
                        let view = view.clone();
                        menu.item(PopupMenuItem::new(label).checked(choice == order).on_click(
                            move |_, _, cx| {
                                Self::refine(&view, cx, |this| this.order = Some(choice));
                            },
                        ))
                    })
            }
        };
        let filter_menu = {
            let (date, created_by) = (self.date, self.created_by);
            let everyone: Vec<(PersonId, String)> = self
                .people
                .iter()
                .map(|person| (person.id(), name_of(person)))
                .collect();
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                // A click on the selected choice clears that filter.
                let menu = DateChoice::ALL.iter().fold(
                    menu.min_w(MENU_WIDTH).label("Last edited"),
                    |menu, &choice| {
                        let view = view.clone();
                        let checked = date == Some(choice);
                        menu.item(
                            PopupMenuItem::new(choice.label())
                                .checked(checked)
                                .on_click(move |_, _, cx| {
                                    Self::refine(&view, cx, |this| {
                                        this.date = (!checked).then_some(choice);
                                    });
                                }),
                        )
                    },
                );
                everyone
                    .iter()
                    .fold(menu.separator().label("Created by"), |menu, (id, name)| {
                        let (view, id) = (view.clone(), *id);
                        let checked = created_by == Some(id);
                        menu.item(PopupMenuItem::new(name.clone()).checked(checked).on_click(
                            move |_, _, cx| {
                                Self::refine(&view, cx, |this| {
                                    this.created_by = (!checked).then_some(id);
                                });
                            },
                        ))
                    })
            }
        };
        let sort_button = tool_button("library-sort", IconName::ArrowUpDown, sort_label, palette);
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
                    .border_1()
                    .border_color(palette.border_primary)
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_BODY)
                            .text_color(palette.content_tertiary)
                            .child(IconName::Search),
                    )
                    .child(div().flex_1().min_w_0().child(self.search.clone()))
                    .test_support(),
            )
            .child(
                // Recents always shows the last open first, thus there Sort is pale and opens
                // no menu.
                match recents {
                    true => sort_button
                        .text_color(palette.content_tertiary)
                        .into_any_element(),
                    false => sort_button
                        .when(self.order.is_some(), |button| {
                            button.text_color(palette.accent)
                        })
                        .dropdown_menu(sort_menu)
                        .into_any_element(),
                },
            )
            .child(
                tool_button(
                    "library-filter",
                    IconName::ListFilter,
                    filter_label,
                    palette,
                )
                .when(filters > 0, |button| button.text_color(palette.accent))
                // The menu ends at the right edge of the column, as the button does.
                .dropdown_menu_with_anchor(Anchor::TopRight, filter_menu),
            )
    }

    /// The header of `column`: its label, and an arrow when the table is sorted by it. A click
    /// sorts the table by it, or turns the order around. In Recents, the order is always the
    /// last open first, thus there a header does nothing.
    fn header_cell(
        &self,
        column: Column,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let palette = Theme::global(cx).palette();
        let order = self.query(cx).order;
        let arrow = [Direction::Ascending, Direction::Descending]
            .into_iter()
            .find(|&direction| column.order(direction) == order)
            .map(|direction| match direction {
                Direction::Ascending => IconName::ArrowUp,
                Direction::Descending => IconName::ArrowDown,
            });
        let view = cx.entity().downgrade();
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
            .when(self.section != Section::Recents, |cell| {
                cell.cursor_pointer()
                    .hover(|style| style.text_color(palette.content_primary))
                    .on_click(move |_, _, cx| {
                        Self::refine(&view, cx, |this| {
                            this.order = Some(column.order(column.next(order)));
                        });
                    })
            })
            .child(label)
            .children(arrow.map(|arrow| div().size(ICON_SIZE).flex_none().child(arrow)))
    }

    /// The header of the table, and its rows, or a line of text when it has no rows.
    fn table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let header = table_row(palette.divider)
            .text_color(palette.content_secondary)
            .child(
                self.header_cell(Column::Title, "Title", cx)
                    .flex_1()
                    .test_support(),
            )
            .child(
                self.header_cell(Column::Edited, "Last edited", cx)
                    .flex_none()
                    .w(DATE_WIDTH)
                    .test_support(),
            )
            .child(
                self.header_cell(Column::Created, "Created", cx)
                    .flex_none()
                    .w(DATE_WIDTH)
                    .test_support(),
            );
        let body = div().flex_1().min_h_0().relative();
        let body = if self.rows.is_empty() {
            let searched = !self.search.read(cx).value().trim().is_empty()
                || self.date.is_some()
                || self.created_by.is_some();
            // While the first answer is on the way, the table is empty and shows no text.
            body.when(self.loading.is_none(), |body| {
                body.child(
                    div()
                        .id("library-empty")
                        .h(TABLE_ROW_HEIGHT)
                        .px(SPACE)
                        .flex()
                        .items_center()
                        .text_color(palette.content_tertiary)
                        .child(if searched {
                            "No results"
                        } else {
                            self.section.empty()
                        })
                        .test_support(),
                )
            })
        } else {
            body.child(
                // `processor` lets the table call `rows` on this view when it draws.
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
            .child(Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Hover))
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
fn tool_button(id: &'static str, icon: IconName, label: String, palette: &Palette) -> Button {
    Button::new(id)
        .ghost()
        .rounded(ButtonRounded::Size(RADIUS_SMALL))
        .icon(icon)
        .label(label)
        .h(CONTROL_HEIGHT)
        .px(SPACE_IN_BORDER)
        .gap(SPACE)
        .border_1()
        .border_color(palette.border_primary)
        .text_color(palette.content_secondary)
}

// Lets the page area listen for `LibraryScreenEvent`.
impl EventEmitter<LibraryScreenEvent> for LibraryScreen {}

impl Render for LibraryScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The theme can have changed since the last render.
        self.search
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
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
                    .child(self.title_row(cx))
                    .child(self.section_tabs(cx))
                    .child(self.toolbar(cx))
                    .child(self.table(cx)),
            )
            .test_support()
    }
}
