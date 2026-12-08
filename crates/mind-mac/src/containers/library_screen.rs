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
//!
//! Each row has the menu of the note that the sidebar also shows: see `page_menu`. It opens
//! from the `…` button of the row and on a right-click. "Rename" opens the rename popover under
//! the row. The checkbox of a row selects it, and while rows are selected, a bar in place of the
//! tabs does a command for all of them. A change of the tab, the order, or a filter clears the
//! selection, and a note that goes to the Trash leaves it.

use std::{collections::HashSet, ops::Range, rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable as _, Pixels, Point, ScrollHandle,
    ScrollStrategy, Subscription, Task, TestSupportExt as _, UniformListScrollHandle, WeakEntity,
    Window, anchored,
    assets::IconName,
    base::{
        POPUP_PRIORITY,
        input::{InputEvent, InputState},
    },
    component::scroll::{Scrollbar, ScrollbarMode},
    deferred, div,
    prelude::*,
    px, uniform_list,
};
use mind_core::{
    DateField, DateRange, Direction, Page, PageCursor, PageId, PageOrder, PageQuery, PageRow,
    PagesService, Person, PersonId,
};

use crate::{
    components::{
        OnClick,
        icon_picker::{IconPicker, PickerTab},
        library_table::{LibraryRow, LibraryTable, TableBody, library_row, row_group},
        library_toolbar::{LibraryTitle, LibraryToolbar, SectionTab, SectionTabs, SelectionBar},
        page_filters::{DateChoice, people_choices, start_of_today},
        scroll_fades::scroll_fades,
    },
    containers::{
        page_menu::{self, OnPageCommand, OpenPageMenu, PageCommand},
        rename_popover::OpenRenamePopover,
    },
    services::library::Library,
    theme::{PAGE_WIDTH, SPACE_2XL, SPACE_L, TABLE_ROW_HEIGHT, Theme},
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
    /// Show the note in a new tab, from the menu of its row.
    OpenInNewTab(Page),
    /// Show the note in a new window, from the menu of its row.
    OpenInNewWindow(Page),
    /// Show the note in the side peek, from the menu of its row.
    OpenInSidePeek(Page),
    /// Open a tab for each of the notes that no tab shows, and stay on the Library.
    OpenInTabs(Vec<Page>),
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
    /// The notes of the selected rows.
    selected: HashSet<PageId>,
    /// The open menu of a row, if any.
    menu: Option<OpenPageMenu<PageId>>,
    /// The menu of a row that a right-click opened at the pointer, if any.
    pointer_menu: Option<OpenPageMenu<PageId>>,
    /// Where the pointer was at the right-click, in the window.
    pointer_menu_at: Point<Pixels>,
    /// The open rename popover of a row, if any.
    popover: Option<OpenRenamePopover<PageId>>,
    /// The open tab of the icon picker of the selected rows, while it is open.
    icon_picker: Option<PickerTab>,
    /// The scroll position of the groups of the icon picker.
    icon_picker_scroll: ScrollHandle,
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
        let observer = cx.observe(&library, |this, library, cx| {
            // A note that went to the Trash leaves the selection and closes its popover.
            let library = library.read(cx);
            this.selected.retain(|id| library.page(*id).is_some());
            if this
                .popover
                .as_ref()
                .is_some_and(|popover| library.page(popover.key).is_none())
            {
                this.popover = None;
            }
            if this.selected.is_empty() {
                this.icon_picker = None;
            }
            this.find(cx);
        });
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
            selected: HashSet::new(),
            menu: None,
            pointer_menu: None,
            pointer_menu_at: Point::default(),
            popover: None,
            icon_picker: None,
            icon_picker_scroll: ScrollHandle::new(),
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
    /// until the new rows come, thus it does not flash while the user types. The tabs call it
    /// when the Library shows again, thus the times of the last visit are new.
    pub fn find(&mut self, cx: &mut Context<Self>) {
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
            this.selected.clear();
            this.icon_picker = None;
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

    /// Makes a callback that runs `f` on this view. A weak handle does not keep the view alive.
    fn callback(
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> OnClick {
        let view = cx.entity().downgrade();
        Rc::new(move |window, cx| {
            let _ = view.update(cx, |this, cx| f(this, window, cx));
        })
    }

    /// The commands of the menu of the note `id`, which this view does.
    fn on_command(id: PageId, cx: &mut Context<Self>) -> OnPageCommand {
        let view = cx.entity().downgrade();
        Rc::new(move |command, window, cx| {
            let _ = view.update(cx, |this, cx| this.run(command, id, window, cx));
        })
    }

    /// Does `command` of the menu of the note `id`.
    fn run(
        &mut self,
        command: PageCommand,
        id: PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let event = match command {
            // The copy shows in the table when the library has it.
            PageCommand::Duplicate => {
                self.library
                    .update(cx, |library, cx| library.duplicate(id, cx));
                return;
            }
            PageCommand::Rename => {
                self.popover = OpenRenamePopover::new(
                    id,
                    id,
                    &self.library,
                    |this: &mut Self| &mut this.popover,
                    window,
                    cx,
                );
                cx.notify();
                return;
            }
            PageCommand::OpenInNewTab => LibraryScreenEvent::OpenInNewTab(page),
            PageCommand::OpenInNewWindow => LibraryScreenEvent::OpenInNewWindow(page),
            PageCommand::OpenInSidePeek => LibraryScreenEvent::OpenInSidePeek(page),
        };
        cx.emit(event);
    }

    /// Opens the menu of the note `id` under the `…` button of its row.
    fn open_menu(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let on_command = Self::on_command(id, cx);
        self.menu = Some(OpenPageMenu::new(
            id,
            &page,
            &self.library,
            on_command,
            |this: &mut Self| &mut this.menu,
            window,
            cx,
        ));
        cx.notify();
    }

    /// Opens the menu of the note `id` at the pointer, after a right-click on its row. The menu
    /// opens below the pointer, or above it when the space below is too small.
    fn open_pointer_menu(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.library.read(cx).page(id).cloned() else {
            return;
        };
        let on_command = Self::on_command(id, cx);
        let menu = OpenPageMenu::new(
            id,
            &page,
            &self.library,
            on_command,
            |this: &mut Self| &mut this.pointer_menu,
            window,
            cx,
        );
        // The focused menu takes the arrow keys and Esc.
        menu.menu.focus_handle(cx).focus(window, cx);
        self.menu = None;
        self.pointer_menu = Some(menu);
        self.pointer_menu_at = window.mouse_position();
        cx.notify();
    }

    /// The menu that a right-click opened, at the pointer, over the rest of the window.
    fn pointer_menu(&self) -> Option<impl IntoElement> {
        let open = self.pointer_menu.as_ref()?;
        Some(
            div().absolute().child(
                deferred(
                    anchored()
                        .position(self.pointer_menu_at)
                        .anchor(open.side.anchor)
                        .snap_to_window_with_margin(px(8.))
                        .child(open.menu.clone()),
                )
                .with_priority(POPUP_PRIORITY),
            ),
        )
    }

    /// Makes the rows in `range`. The table calls it only for the rows on the screen.
    fn row_elements(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = Theme::global(cx).palette();
        let now = SystemTime::now();
        let view = cx.entity().downgrade();
        let selecting = !self.selected.is_empty();
        self.rows[range.clone()]
            .iter()
            .zip(range)
            .map(|(row, index)| {
                let id = row.page().id();
                let menu = self
                    .menu
                    .as_ref()
                    .filter(|menu| menu.key == id)
                    .map(|menu| (&menu.menu, menu.side));
                let popover = self.popover.as_ref().filter(|popover| popover.key == id);
                let menu_button = page_menu::menu_button(
                    ("library-row-menu", index as u64),
                    index,
                    &row_group(index),
                    menu,
                    Self::callback(cx, move |this, window, cx| this.open_menu(id, window, cx)),
                    cx,
                );
                let page = row.page().clone();
                let open = view.clone();
                let element = library_row(LibraryRow {
                    row,
                    index,
                    now,
                    palette,
                    checked: self.selected.contains(&id),
                    selecting,
                    menu_open: menu.is_some()
                        || popover.is_some()
                        || self
                            .pointer_menu
                            .as_ref()
                            .is_some_and(|open| open.key == id),
                    menu_button,
                    on_context_menu: Self::callback(cx, move |this, window, cx| {
                        this.open_pointer_menu(id, window, cx)
                    }),
                    on_open: Rc::new(move |_, cx| {
                        let _ = open.update(cx, |_, cx| {
                            cx.emit(LibraryScreenEvent::Open(page.clone()));
                        });
                    }),
                    on_check: Self::callback(cx, move |this, _, cx| this.toggle(id, cx)),
                });
                match popover {
                    Some(popover) => {
                        popover.wrap(element, ("library-rename-popover", index as u64), cx)
                    }
                    None => element,
                }
            })
            .collect()
    }

    /// Selects the row of the note `id`, or takes it out of the selection.
    fn toggle(&mut self, id: PageId, cx: &mut Context<Self>) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        if self.selected.is_empty() {
            self.icon_picker = None;
        }
        cx.notify();
    }

    /// The state of the checkbox of the header: `Some(true)` when all the rows are selected,
    /// `Some(false)` when none is, and `None` when some are.
    fn select_all_state(&self) -> Option<bool> {
        if self.selected.is_empty() {
            Some(false)
        } else if self
            .rows
            .iter()
            .all(|row| self.selected.contains(&row.page().id()))
        {
            Some(true)
        } else {
            None
        }
    }

    /// Selects all the rows that loaded, or none when all of them are selected.
    fn toggle_all(&mut self, cx: &mut Context<Self>) {
        if self.select_all_state() == Some(true) {
            self.selected.clear();
            self.icon_picker = None;
        } else {
            self.selected
                .extend(self.rows.iter().map(|row| row.page().id()));
        }
        cx.notify();
    }

    /// The selected notes, in the order of the table, as the library has them now.
    fn selected_pages(&self, cx: &App) -> Vec<Page> {
        let library = self.library.read(cx);
        self.rows
            .iter()
            .map(|row| row.page().id())
            .filter(|id| self.selected.contains(id))
            .filter_map(|id| library.page(id).cloned())
            .collect()
    }

    /// Adds the selected notes to the favourites, or removes them when all are favourites.
    fn favourite_selected(&mut self, cx: &mut Context<Self>) {
        let pages = self.selected_pages(cx);
        let favourite = !pages.iter().all(|page| page.favourite().is_some());
        self.library.update(cx, |library, cx| {
            for page in &pages {
                library.set_favourite(page.id(), favourite, cx);
            }
        });
    }

    /// Gives the selected notes the icon `icon`, or removes their icons with `None`, and closes
    /// the picker.
    fn set_selected_icon(&mut self, icon: Option<String>, cx: &mut Context<Self>) {
        let ids: Vec<PageId> = self.selected.iter().copied().collect();
        self.library.update(cx, |library, cx| {
            for id in ids {
                library.set_icon(id, icon.clone(), cx);
            }
        });
        self.icon_picker = None;
        cx.notify();
    }

    /// Moves the selected notes to the Trash, and clears the selection.
    fn trash_selected(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<PageId> = self.selected.drain().collect();
        self.icon_picker = None;
        self.library.update(cx, |library, cx| {
            for id in ids {
                library.trash(id, cx);
            }
        });
        cx.notify();
    }

    /// The bar of the selected rows.
    fn selection_bar(&self, cx: &mut Context<Self>) -> SelectionBar {
        let favourites = self
            .selected_pages(cx)
            .iter()
            .all(|page| page.favourite().is_some());
        let view = cx.entity().downgrade();
        let icon_picker = self.icon_picker.map(|tab| {
            let (tab_view, pick_view) = (view.clone(), view);
            IconPicker {
                tab,
                scroll: self.icon_picker_scroll.clone(),
                on_tab: Rc::new(move |tab, _, cx| {
                    let _ = tab_view.update(cx, |this, cx| {
                        this.icon_picker = Some(tab);
                        cx.notify();
                    });
                }),
                on_pick: Rc::new(move |icon, _, cx| {
                    let _ = pick_view.update(cx, |this, cx| this.set_selected_icon(icon, cx));
                }),
            }
        });
        SelectionBar {
            count: self.selected.len(),
            favourites,
            icon_picker,
            on_open_in_tabs: Self::callback(cx, |this, _, cx| {
                cx.emit(LibraryScreenEvent::OpenInTabs(this.selected_pages(cx)));
            }),
            on_favourite: Self::callback(cx, |this, _, cx| this.favourite_selected(cx)),
            on_edit_icon: Self::callback(cx, |this, _, cx| {
                this.icon_picker = Some(PickerTab::default());
                cx.notify();
            }),
            on_close_icon_picker: Self::callback(cx, |this, _, cx| {
                this.icon_picker = None;
                cx.notify();
            }),
            on_trash: Self::callback(cx, |this, _, cx| this.trash_selected(cx)),
        }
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
                        // `processor` lets the table call `row_elements` on this view when it
                        // draws. One item more than the rows: the space after the last row.
                        uniform_list(
                            "library-rows",
                            self.rows.len() + 1,
                            cx.processor(|this, range: Range<usize>, _, cx| {
                                let count = this.rows.len();
                                if range.end + LOAD_AHEAD >= count {
                                    this.load_more(cx);
                                }
                                let mut rows =
                                    this.row_elements(range.start..range.end.min(count), cx);
                                if range.end > count {
                                    rows.push(end_space());
                                }
                                rows
                            }),
                        )
                        .track_scroll(&self.scroll)
                        // No padding: the list draws only the rows inside its padding, thus a
                        // row in the space of a bottom padding shows in some frames and not in
                        // others. An empty item after the last row gives the space.
                        .size_full(),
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
            select_all: self.select_all_state(),
            on_select_all: Self::callback(cx, |this, _, cx| this.toggle_all(cx)),
            on_sort: Rc::new(move |column, _, cx| {
                Self::refine(&view, cx, |this| {
                    this.order = Some(column.order(column.next(order)));
                });
            }),
            body,
        }
    }
}

/// The empty item after the last row, thus the last row does not touch the window edge. It is
/// as high as a row, because each item of the list must be.
fn end_space() -> AnyElement {
    div()
        .id("library-rows-end")
        .h(TABLE_ROW_HEIGHT)
        .test_support()
        .into_any_element()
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
                    // While rows are selected, their bar is in place of the tabs, as in Notion.
                    .child(if self.selected.is_empty() {
                        self.section_tabs(cx).into_any_element()
                    } else {
                        self.selection_bar(cx).into_any_element()
                    })
                    .child(self.toolbar(cx))
                    .child(self.table(cx)),
            )
            .children(self.pointer_menu())
            .test_support()
    }
}
