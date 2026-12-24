//! What: This file is responsible for the Library screen. A tab shows it after a click on
//! "Library" in the sidebar. The screen has the title "Library", a blue "Create page" button, the
//! tabs Recents, Favorites, and Private, a search field with Sort and Filter, and a table of the notes
//! of the selected tab.
//! Why: as in Notion, the sidebar shows the notes as a tree. The Library shows all of them in
//! one table, which the user can search, sort, and filter.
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

mod parts;
mod row_menu;
mod selection;

use std::{cell::Cell, collections::HashSet, ops::Range, rc::Rc, time::SystemTime};

use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, Pixels, Point, ScrollHandle, ScrollStrategy,
    Subscription, TestSupportExt as _, UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    canvas,
    component::scroll::{Scrollbar, ScrollbarMode},
    div,
    prelude::*,
    uniform_list,
};
use mind_core::{DateChoice, Direction, Page, PageId, PageOrder, PageQuery};

use crate::{
    components::{
        OnClick,
        icon_picker::PickerTab,
        library_table::{
            LibraryRow, LibraryTable, TableBody, library_row, row_group, visible_dates,
        },
        library_toolbar::{LibraryTitle, LibraryToolbar, SectionTab, SectionTabs},
        scroll_fades::scroll_fades,
    },
    containers::page_list::{LOAD_FAILED, PageList},
    containers::{
        page_menu::{self, OpenPageMenu},
        rename_popover::OpenRenamePopover,
    },
    services::library::{self, Library, LibraryEvent},
    theme::{PAGE_WIDTH, SPACE, SPACE_2XL, SPACE_L, TABLE_ROW_HEIGHT, Theme},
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
    /// The rows of the table, which load in batches.
    list: PageList,
    /// The scroll position of the table. The table and its scrollbar share it.
    scroll: UniformListScrollHandle,
    /// How many time columns fit in the column of the screen. The column measures it in each
    /// frame, and the view draws again when it changes.
    dates: Rc<Cell<usize>>,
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
    /// The favourites at the last change of the library, to see when they change.
    favourites: Vec<PageId>,
    /// Updates the rows when a note changes, such as a rename in the sidebar.
    _library: Subscription,
    /// Takes the rows of notes that go to the Trash out, and loads again when notes come back.
    _library_events: Subscription,
}

impl LibraryScreen {
    /// Makes the screen of the notes in `library`. It shows all the notes first.
    pub fn new(library: Entity<Library>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search pages"));
        let search_events = cx.subscribe(&search, |this, _, event, cx| {
            if let InputEvent::Change = event {
                this.find(cx);
            }
        });
        // A change of a note, such as a rename or a new icon, updates its row in place, thus
        // the rows that loaded and the scroll position stay, and no query runs at each key of
        // a rename. Only a note that comes back, or a new favourite in Favorites, asks the
        // database again, because only the database knows where the row goes.
        let observer = cx.observe(&library, |this, library, cx| {
            let library = library.read(cx);
            let mut rows_changed = false;
            for row in &mut this.list.rows {
                if let Some(page) = library.page(row.page().id())
                    && page != row.page()
                {
                    row.set_page(page.clone());
                    rows_changed = true;
                }
            }
            let favourites: Vec<_> = library.favourites().map(Page::id).collect();
            let favourites_changed = favourites != this.favourites;
            this.favourites = favourites;
            if this.section == Section::Favorites && favourites_changed {
                this.find(cx);
            }
            // A change of a note that is not in the table, such as a key in the title of an
            // open note, does not draw the table again.
            if rows_changed || favourites_changed {
                cx.notify();
            }
        });
        let events = cx.subscribe(&library, |this, _, event, cx| match event {
            // The rows of the notes leave the table, the selection, and the popover.
            LibraryEvent::Trashed(ids) => {
                this.list.rows.retain(|row| !ids.contains(&row.page().id()));
                this.selected.retain(|id| !ids.contains(id));
                if this
                    .popover
                    .as_ref()
                    .is_some_and(|popover| ids.contains(&popover.key))
                {
                    this.popover = None;
                }
                if this.selected.is_empty() {
                    this.icon_picker = None;
                }
                cx.notify();
            }
            LibraryEvent::Restored | LibraryEvent::Reloaded(_) => this.find(cx),
            LibraryEvent::Renamed(..)
            | LibraryEvent::Deleted
            | LibraryEvent::Moved
            | LibraryEvent::FavouriteMoved
            | LibraryEvent::NoteSaved
            | LibraryEvent::AssistantChanged(_) => {}
        });
        let mut this = Self {
            library,
            section: Section::Private,
            search,
            order: None,
            date: None,
            list: PageList::default(),
            scroll: UniformListScrollHandle::new(),
            dates: Rc::new(Cell::new(usize::MAX)),
            selected: HashSet::new(),
            menu: None,
            pointer_menu: None,
            pointer_menu_at: Point::default(),
            popover: None,
            icon_picker: None,
            icon_picker_scroll: ScrollHandle::new(),
            _search_events: search_events,
            favourites: Vec::new(),
            _library: observer,
            _library_events: events,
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
            date: self.date.map(|choice| choice.range(SystemTime::now())),
            favourites_only: self.section == Section::Favorites,
            titles_only: false,
        }
    }

    /// Asks the database for the rows again, from the first one. The table keeps the old rows
    /// until the new rows come, thus it does not flash while the user types. The tabs call it
    /// when the Library shows again, thus the times of the last visit are new.
    pub fn find(&mut self, cx: &mut Context<Self>) {
        let batch = self.library.read(cx).find(self.query(cx), None);
        self.list
            .load(batch, true, |this| &mut this.list, |_, cx| cx.notify(), cx);
    }

    /// Asks the database for the next batch, when more rows match and no answer is on the way.
    fn load_more(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.list.next() else {
            return;
        };
        let batch = self.library.read(cx).find(self.query(cx), Some(next));
        self.list
            .load(batch, false, |this| &mut this.list, |_, cx| cx.notify(), cx);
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

    /// Makes a new note inside `parent`, or at the top level for `None`. When the database has
    /// made it, the note opens in this tab.
    fn create_page(&mut self, parent: Option<PageId>, cx: &mut Context<Self>) {
        let screen = cx.entity().downgrade();
        self.library.update(cx, |library, cx| {
            library.create(parent, library::Section::Private, cx, move |page, cx| {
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

/// An empty element that fills the column. In each frame it counts the time columns that fit in
/// the width of the column, and when the count changes, the view draws again.
fn measure_dates(dates: &Rc<Cell<usize>>, view: WeakEntity<LibraryScreen>) -> impl IntoElement {
    let dates = dates.clone();
    canvas(
        move |bounds, window, cx| {
            let fit = visible_dates(bounds.size.width, window.rem_size());
            if dates.replace(fit) != fit {
                let view = view.clone();
                window.defer(cx, move |_, cx| {
                    let _ = view.update(cx, |_, cx| cx.notify());
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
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
        let create_view = create.clone();
        div()
            .id("library-screen")
            .size_full()
            .flex()
            // The column is centred and 900 px wide at most, thus a wide pane keeps its wide
            // margins. A narrow pane keeps only a small one, thus the column gets the room.
            .px(SPACE)
            .pt(SPACE_2XL)
            .child(
                div()
                    .flex_1()
                    // The column is never wider than the pane. When the pane is narrow, the
                    // table folds its time columns: see `measure_dates`.
                    .min_w_0()
                    .mx_auto()
                    .max_w(PAGE_WIDTH)
                    .h_full()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(SPACE_L)
                    .child(LibraryTitle {
                        on_create_page: Rc::new(move |_, cx| {
                            let _ = create.update(cx, |this, cx| this.create_page(None, cx));
                        }),
                    })
                    // While rows are selected, their bar is in place of the tabs, as in Notion.
                    .child(if self.selected.is_empty() {
                        self.section_tabs(cx).into_any_element()
                    } else {
                        self.selection_bar(cx).into_any_element()
                    })
                    .child(self.toolbar(cx))
                    .child(self.table(cx))
                    .child(measure_dates(&self.dates, create_view)),
            )
            .children(self.pointer_menu(cx))
            .test_support()
    }
}
