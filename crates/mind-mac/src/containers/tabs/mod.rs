//! What: This file is responsible for the tabs area on the right of the window. The area has the
//! tabs, the bar of the open note, the note, and the side peek.
//! Why: as in a browser, the user keeps several notes open in tabs and goes from one to
//! another. Each tab keeps its note where the user left it. As in Notion, the side peek shows a
//! second note next to the open note.
//! How: a view with a list of tabs. A click on a note in the sidebar shows it in the active tab,
//! or goes to the tab that already shows it. The arrows of the bar go back and forward in the
//! history of the active tab. As in Safari, they always stay in that tab, thus two tabs can then
//! show one note. The side peek can show the note of a tab also. Two editor views of one note edit
//! the same text. The database loads a note on its own thread, thus the window does not wait for the
//! disk. The view tells the main window which note is active, and the main window tells the sidebar.
//! The view listens to the library: a rename shows in the tab, the bar, the title, and the side
//! peek, and a note that went to the Trash closes its tab and its side peek, also when another window
//! did it. `path` keeps the path of each note on the screen. A tab can also show the Library screen in
//! place of a note. The menu of a tab closes groups of tabs, or moves the note of the tab to the
//! side peek.

mod bars;
mod closing;
mod database;
mod history;
mod opening;
mod path;
mod render;
mod side_peek;

use std::{
    mem,
    ops::Range,
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui_kit::{
    App, Bounds, Context, DismissEvent, Entity, EventEmitter, Focusable as _, Rems, Rgba,
    Subscription, Task, TestSupportExt as _, Window, component::menu::PopupMenu, div, point,
    prelude::*, px, size,
};
use mind_core::{HistoryStep, Page, PageId, TabHistory, Visit, is_just_now};
use mind_editor::BlockId;

use crate::{
    components::{
        OnPick,
        page_bar::{PageBar, PageBarContent},
        popup_side::{Align, PopupSide},
        shown_title,
        tab_bar::{OnTabCommand, TabBar, TabCommand, TabItem, tab_menu},
    },
    containers::{
        backlinks::OpenPage,
        database::DatabaseView,
        editor::{EditorView, MakeDatabase, TitleEdited},
        library_screen::{LibraryScreen, LibraryScreenEvent},
        load::Wait,
    },
    services::{
        alert,
        library::{Library, LibraryEvent},
        note::Edited,
    },
    theme::{MENU_HEIGHT, TAB_BAR_HEIGHT, TEXT_BODY, Theme},
};

/// What the tabs area tells the main window.
#[derive(Debug, Clone)]
pub enum TabsEvent {
    /// The active tab changed, or its note changed. `None` is a tab with no note.
    Selected(Option<PageId>),
    /// The user added an empty tab with `+`. The main window opens the search window for it.
    NewTab,
    /// Show the note in a new window, from the menu of a row of the Library.
    OpenInNewWindow(Page),
}

/// One tab, or the side peek.
#[derive(Default)]
struct Tab {
    /// The places that the tab showed, for the arrows of its bar. The side peek has no arrows, thus
    /// its history is empty.
    history: TabHistory,
    /// The note of the tab. A new tab has none.
    page: Option<Page>,
    /// The path of the note in the tree, for its bar. `refresh_paths` keeps it correct while the
    /// note is on the screen.
    path: Rc<[Page]>,
    /// The view of the note, when the database has loaded it.
    editor: Option<Entity<EditorView>>,
    /// The number of the load of the note: see `TabsView::loads`.
    load: u64,
    /// The load of the note. To drop it cancels the load.
    _loading: Option<Task<()>>,
    /// The listeners for edits of the title in the editor view, for its links to pages, and for
    /// "/database".
    _editor_events: Option<[Subscription; 3]>,
    /// The time of the last change of the note, for the bar. Each edit sets it to now. `None`
    /// while the database has not answered.
    edited: Option<SystemTime>,
    /// The listener for edits of the text of the note.
    _note_edits: Option<Subscription>,
    /// The view of the database, when the page is a database and has loaded.
    database: Option<Entity<DatabaseView>>,
    /// What the tab shows while the database is not there.
    wait: Wait,
    /// The listener for the rows and the backlinks that the database opens.
    _database_events: Option<Subscription>,
    /// The listener for the pages that the fields of a row open.
    _row_events: Option<Subscription>,
    /// The Library screen, when the tab shows it in place of a note.
    library_screen: Option<Entity<LibraryScreen>>,
    /// The listener for the notes that the Library screen opens.
    _library_screen_events: Option<Subscription>,
}

/// The open menu of one tab.
struct TabMenu {
    /// The index of the tab.
    index: usize,
    /// The menu. The view keeps it while it is open, thus it keeps its keyboard selection from
    /// one frame to the next.
    menu: Entity<PopupMenu>,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

/// The tabs area.
pub struct TabsView {
    /// The notes of the app. All the windows share it.
    library: Entity<Library>,
    /// The tabs, from left to right. There is always at least one.
    tabs: Vec<Tab>,
    /// The index of the active tab.
    active: usize,
    /// The side peek, when it is open. Its note is always set. A window has at most one.
    peek: Option<Tab>,
    /// The part of the width of the tabs area that the side peek takes. It stays when the side
    /// peek closes, thus the next side peek opens with the same width.
    peek_share: f32,
    /// The open menu of a tab, when there is one.
    tab_menu: Option<TabMenu>,
    /// The histories of the tabs that closed, the last one at the end, for ⌘⇧T. A tab whose note
    /// goes to the Trash leaves the list.
    closed: Vec<TabHistory>,
    /// The line to show when the note loads, after a click on an item of the changes that met.
    reveal: Option<(PageId, BlockId)>,
    /// The number of loads until now. Two tabs can show one note, thus the answer of a load finds
    /// its tab by the number of the load, and not by the note.
    loads: u64,
    /// The left edge of the tabs area in the window: the width of the sidebar, or 0 when it is
    /// hidden. The row of tabs needs it for the width of the tabs.
    left: Rems,
    /// Draws the bar again each 30 seconds, thus a time such as "5m ago" stays correct.
    _clock: Task<()>,
    /// The listener for renames and for notes that go to the Trash.
    _library: Subscription,
    /// The listener for all the changes of the tree, for the paths.
    _tree: Subscription,
}

impl TabsView {
    /// Makes the tabs area with one empty tab, `left` from the left edge of the window.
    pub fn new(
        library: Entity<Library>,
        left: Rems,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `subscribe_in` gives the listener the window, which the title input needs.
        let events = cx.subscribe_in(&library, window, |this, _, event, window, cx| match event {
            LibraryEvent::Renamed(id, title) => this.rename(*id, title, window, cx),
            LibraryEvent::Trashed(ids) | LibraryEvent::Reloaded(ids) => {
                this.remove_trashed(ids, cx);
            }
            LibraryEvent::Restored
            | LibraryEvent::Deleted
            | LibraryEvent::Moved
            | LibraryEvent::FavouriteMoved
            | LibraryEvent::NoteSaved
            | LibraryEvent::AssistantChanged(_) => {}
        });
        let tree = cx.observe(&library, |this, _, cx| this.refresh_paths(cx));
        let clock = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                let updated = this.update(cx, |this, cx| {
                    if this.tabs[this.active].page.is_some() {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    return;
                }
            }
        });
        Self {
            library,
            tabs: vec![Tab::default()],
            active: 0,
            peek: None,
            peek_share: side_peek::DEFAULT_SHARE,
            tab_menu: None,
            reveal: None,
            closed: Vec::new(),
            loads: 0,
            left,
            _clock: clock,
            _library: events,
            _tree: tree,
        }
    }

    /// Moves the left edge of the tabs area to `left`, after the sidebar opens, closes, or gets
    /// a new width.
    pub fn set_left(&mut self, left: Rems, cx: &mut Context<Self>) {
        self.left = left;
        cx.notify();
    }

    /// Sets the time of the last change of the note in the tab of the load `load` to now. An edit
    /// comes with each key, thus the bar draws again only when its text changes: the first edit
    /// after "5m ago", not each edit after "just now".
    fn edited(&mut self, load: u64, cx: &mut Context<Self>) {
        let Some(tab) = self.loading_tab(load) else {
            return;
        };
        let now = SystemTime::now();
        let just_now = tab.edited.is_some_and(|then| is_just_now(then, now));
        tab.edited = Some(now);
        if !just_now {
            cx.notify();
        }
    }

    /// Opens the find bar over the note of the active tab, when the tab shows a note.
    pub fn find_in_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.tabs[self.active].editor {
            editor.update(cx, |editor, cx| editor.open_find(window, cx));
        }
    }

    /// The editor of the note in the active tab, or `None` when the tab shows no note.
    pub fn active_editor(&self) -> Option<&Entity<EditorView>> {
        self.tabs[self.active].editor.as_ref()
    }

    /// Scrolls the note of the active tab to its title, and selects all of the title, thus
    /// typing renames the note.
    pub fn rename_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &self.tabs[self.active].editor {
            editor.update(cx, |editor, cx| editor.rename(window, cx));
        }
        if let Some(database) = &self.tabs[self.active].database {
            database.update(cx, |database, cx| database.rename(window, cx));
        }
    }

    /// Shows the new title of the note `id` in its tab, in the bar, in the side peek, and in
    /// their title inputs. When a title input made the rename, it already shows the title and
    /// stays as it is.
    fn rename(&mut self, id: PageId, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.tabs.iter_mut().chain(&mut self.peek);
        for tab in tabs.filter(|tab| tab.page.as_ref().is_some_and(|page| page.id() == id)) {
            if let Some(page) = &mut tab.page {
                page.set_title(title);
            }
            tab.edited = Some(SystemTime::now());
            if let Some(editor) = &tab.editor {
                editor.update(cx, |editor, cx| editor.set_title(title, window, cx));
            }
            cx.notify();
        }
    }

    /// Makes tab `index` active. The Library asks for its rows again, thus the times of the last
    /// visit are new.
    fn activate(&mut self, index: usize, cx: &mut Context<Self>) {
        self.active = index;
        if let Some(screen) = &self.tabs[index].library_screen {
            screen.update(cx, |screen, cx| screen.find(cx));
        }
        self.selected(cx);
    }

    /// Moves the note of the active tab to the Trash. When the database has done it, the library
    /// tells each window, and the tab closes.
    fn trash_active(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.tabs[self.active].page.as_ref().map(Page::id) else {
            return;
        };
        self.library
            .update(cx, |library, cx| library.trash(vec![id], cx));
    }

    /// Returns the index of the tab that shows the note `id`.
    fn tab_of(&self, id: PageId) -> Option<usize> {
        self.tab_with(|tab| tab.page.as_ref().is_some_and(|page| page.id() == id))
    }

    /// Returns the index of a tab that `shows` accepts: the active tab first, because two tabs can
    /// show one note.
    fn tab_with(&self, shows: impl Fn(&Tab) -> bool) -> Option<usize> {
        if shows(&self.tabs[self.active]) {
            return Some(self.active);
        }
        self.tabs.iter().position(shows)
    }

    /// Returns the tab, or the side peek, that shows the note of the load `load`. `None` when it
    /// closed or shows another note now.
    fn loading_tab(&mut self, load: u64) -> Option<&mut Tab> {
        let mut tabs = self.tabs.iter_mut().chain(&mut self.peek);
        tabs.find(|tab| tab.load == load)
    }

    /// Tells the main window the note of the active tab, and draws again.
    fn selected(&mut self, cx: &mut Context<Self>) {
        self.refresh_paths(cx);
        let id = self.tabs[self.active].page.as_ref().map(Page::id);
        cx.emit(TabsEvent::Selected(id));
        cx.notify();
    }
}

// Lets the main window listen for `TabsEvent`.
impl EventEmitter<TabsEvent> for TabsView {}
