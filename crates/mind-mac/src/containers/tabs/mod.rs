//! What: This file is responsible for the tabs area on the right of the window. The area has the
//! tabs, the bar of the open note, the note, and the side peek.
//! Why: as in a browser, the user keeps several notes open in tabs and goes from one to
//! another. Each tab keeps its note where the user left it. As in Notion, the side peek shows a
//! second note next to the open note.
//! How: a view with a list of tabs. A click on a note in the sidebar shows it in the active tab,
//! or goes to the tab that already shows it. Thus each note has at most one tab in a window.
//! The side peek can show the note of a tab also, thus two editor views can show one note. The
//! database loads a note on its own thread, thus the window does not wait for the disk. The view
//! tells the main window which note is active, and the main window tells the sidebar. The view
//! listens to the library: a rename shows in the tab, the bar, the title, and the side peek, and
//! a note that went to the Trash closes its tab and its side peek, also when another window did
//! it. A tab can also show the Library screen in place of a note. The menu of a tab closes
//! groups of tabs, or moves the note of the tab to the side peek.

mod bars;
mod closing;
mod side_peek;

use std::{
    ops::Range,
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui_kit::{
    Bounds, Context, DismissEvent, Entity, EventEmitter, Focusable as _, Rems, Rgba, Subscription,
    Task, TestSupportExt as _, Window, component::menu::PopupMenu, div, point, prelude::*, px,
    size,
};
use mind_core::{Page, PageId, is_just_now};

use crate::{
    components::{
        page_bar::{PageBar, PageBarContent},
        popup_side::{Align, PopupSide},
        shown_title,
        tab_bar::{OnTabCommand, TabBar, TabCommand, TabItem, tab_menu},
    },
    containers::{
        editor::{EditorView, TitleEdited},
        library_screen::{LibraryScreen, LibraryScreenEvent},
    },
    services::{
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
    /// The note of the tab. A new tab has none.
    page: Option<Page>,
    /// The view of the note, when the database has loaded it.
    editor: Option<Entity<EditorView>>,
    /// The load of the note. To drop it cancels the load.
    _loading: Option<Task<()>>,
    /// The listener for edits of the title in the editor view.
    _title_edits: Option<Subscription>,
    /// The time of the last change of the note, for the bar. Each edit sets it to now. `None`
    /// while the database has not answered.
    edited: Option<SystemTime>,
    /// The listener for edits of the text of the note.
    _note_edits: Option<Subscription>,
    /// The Library screen, when the tab shows it in place of a note.
    library_screen: Option<Entity<LibraryScreen>>,
    /// The listener for the notes that the Library screen opens.
    _library_screen_events: Option<Subscription>,
}

/// What a tab that closed showed, thus ⌘⇧T can open it again.
#[derive(Debug, Clone)]
enum ClosedTab {
    Page(Page),
    Library,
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
    /// The tabs that closed, the last one at the end, for ⌘⇧T. A note that goes to the Trash
    /// leaves the list.
    closed: Vec<ClosedTab>,
    /// The left edge of the tabs area in the window: the width of the sidebar, or 0 when it is
    /// hidden. The row of tabs needs it for the width of the tabs.
    left: Rems,
    /// Draws the bar again each 30 seconds, thus a time such as "5m ago" stays correct.
    _clock: Task<()>,
    /// The listener for renames and for notes that go to the Trash.
    _library: Subscription,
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
            LibraryEvent::Trashed(ids) => {
                for id in ids {
                    if let Some(index) = this.tab_of(*id) {
                        this.close(index, cx);
                    }
                    if this.peek_of(*id).is_some() {
                        this.close_side_peek(cx);
                    }
                }
                this.closed.retain(
                    |tab| !matches!(tab, ClosedTab::Page(page) if ids.contains(&page.id())),
                );
            }
            LibraryEvent::Restored | LibraryEvent::Moved => {}
        });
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
            closed: Vec::new(),
            left,
            _clock: clock,
            _library: events,
        }
    }

    /// Moves the left edge of the tabs area to `left`, after the sidebar opens, closes, or gets
    /// a new width.
    pub fn set_left(&mut self, left: Rems, cx: &mut Context<Self>) {
        self.left = left;
        cx.notify();
    }

    /// Shows `page` in the active tab. When a tab already shows it, that tab becomes active, and
    /// the note stays where the user left it.
    pub fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let id = page.id();
        if let Some(index) = self.tab_of(id) {
            self.activate(index, cx);
            return;
        }
        let loading = self.load(
            id,
            Self::tab_mut,
            |theme| theme.palette().bg_base,
            window,
            cx,
        );
        // The new tab value drops the earlier load of this tab, which stops.
        self.tabs[self.active] = Tab {
            page: Some(page),
            _loading: Some(loading),
            ..Tab::default()
        };
        self.selected(cx);
    }

    /// Loads the note `id` on the database thread. Then it puts an editor view of the note in the
    /// tab that `find` gives, on the background that `background` gives. When `find` gives no
    /// tab, the tab closed or shows another note now, and the view is not made.
    fn load(
        &self,
        id: PageId,
        find: fn(&mut Self, PageId) -> Option<&mut Tab>,
        background: fn(&Theme) -> Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let note = self.library.read(cx).open(id);
        let edited = self.library.read(cx).edited(id);
        // `spawn_in` gives the task the window, which the title input needs.
        cx.spawn_in(window, async move |this, cx| match note.await {
            Ok((page, document)) => {
                // The bar needs this time only, thus a failed read leaves it empty.
                let edited = edited.await.ok();
                // `update` fails only when the tabs area is gone. Then there is nothing to show.
                let _ = this.update_in(cx, |this, window, cx| {
                    if find(this, id).is_none() {
                        return;
                    }
                    let note = this
                        .library
                        .update(cx, |library, cx| library.note(id, document, cx));
                    let note_edits = cx.subscribe(&note, move |this, _, _: &Edited, cx| {
                        this.edited(find, id, cx)
                    });
                    let library = this.library.read(cx);
                    let media = (library.pictures().clone(), library.web_views().clone());
                    let editor = cx.new(|cx| {
                        EditorView::new(page.title(), note, media, background, window, cx)
                    });
                    let title_edits =
                        cx.subscribe(&editor, move |this, _, TitleEdited(title), cx| {
                            this.library
                                .update(cx, |library, cx| library.rename(id, title, cx));
                        });
                    let Some(tab) = find(this, id) else {
                        return;
                    };
                    tab.page = Some(page);
                    tab.editor = Some(editor);
                    tab._title_edits = Some(title_edits);
                    tab.edited = edited;
                    tab._note_edits = Some(note_edits);
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the note did not open: {error}"),
        })
    }

    /// Sets the time of the last change of the note `id` in the tab that `find` gives to now.
    /// An edit comes with each key, thus the bar draws again only when its text changes: the
    /// first edit after "5m ago", not each edit after "just now".
    fn edited(
        &mut self,
        find: fn(&mut Self, PageId) -> Option<&mut Tab>,
        id: PageId,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = find(self, id) else {
            return;
        };
        let now = SystemTime::now();
        let just_now = tab.edited.is_some_and(|then| is_just_now(then, now));
        tab.edited = Some(now);
        if !just_now {
            cx.notify();
        }
    }

    /// Shows `page` in a new tab on the right of the active tab, and makes that tab active. When
    /// a tab already shows it, that tab becomes active.
    pub fn open_in_new_tab(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.tab_of(page.id()) {
            self.activate(index, cx);
            return;
        }
        self.active += 1;
        self.tabs.insert(self.active, Tab::default());
        self.open(page, window, cx);
    }

    /// Adds a tab on the right of the active tab for each of `pages` that no tab shows, in
    /// their order. The active tab stays active.
    fn open_in_tabs(&mut self, pages: Vec<Page>, window: &mut Window, cx: &mut Context<Self>) {
        let mut index = self.active;
        for page in pages {
            if self.tab_of(page.id()).is_some() {
                continue;
            }
            let loading = self.load(
                page.id(),
                Self::tab_mut,
                |theme| theme.palette().bg_base,
                window,
                cx,
            );
            index += 1;
            self.tabs.insert(
                index,
                Tab {
                    page: Some(page),
                    _loading: Some(loading),
                    ..Tab::default()
                },
            );
        }
        cx.notify();
    }

    /// Shows the Library in the active tab. When a tab already shows it, that tab becomes
    /// active.
    pub fn open_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.library_screen.is_some())
        {
            self.activate(index, cx);
            return;
        }
        let library = self.library.clone();
        let screen = cx.new(|cx| LibraryScreen::new(library, window, cx));
        let events = cx.subscribe_in(&screen, window, |this, _, event, window, cx| {
            match event.clone() {
                LibraryScreenEvent::Open(page) => this.open(page, window, cx),
                LibraryScreenEvent::OpenInNewTab(page) => this.open_in_new_tab(page, window, cx),
                LibraryScreenEvent::OpenInSidePeek(page) => {
                    this.open_in_side_peek(page, window, cx);
                }
                LibraryScreenEvent::OpenInTabs(pages) => this.open_in_tabs(pages, window, cx),
                LibraryScreenEvent::OpenInNewWindow(page) => {
                    cx.emit(TabsEvent::OpenInNewWindow(page));
                }
            }
        });
        self.tabs[self.active] = Tab {
            library_screen: Some(screen),
            _library_screen_events: Some(events),
            ..Tab::default()
        };
        self.selected(cx);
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

    /// Adds an empty tab on the right of the active tab, as in Notion, makes it active, and asks
    /// for the search window.
    pub fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.tabs.insert(self.active + 1, Tab::default());
        self.activate(self.active + 1, cx);
        cx.emit(TabsEvent::NewTab);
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
        self.tabs
            .iter()
            .position(|tab| tab.page.as_ref().is_some_and(|page| page.id() == id))
    }

    /// Returns the tab that shows the note `id`.
    fn tab_mut(&mut self, id: PageId) -> Option<&mut Tab> {
        let index = self.tab_of(id)?;
        Some(&mut self.tabs[index])
    }

    /// Tells the main window the note of the active tab, and draws again.
    fn selected(&self, cx: &mut Context<Self>) {
        let id = self.tabs[self.active].page.as_ref().map(Page::id);
        cx.emit(TabsEvent::Selected(id));
        cx.notify();
    }
}

// Lets the main window listen for `TabsEvent`.
impl EventEmitter<TabsEvent> for TabsView {}

impl Render for TabsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let tab = &self.tabs[self.active];
        let content = div().id("page-content").flex_1().min_h_0();
        let content = if let Some(screen) = &tab.library_screen {
            content.child(screen.clone())
        } else {
            match (&tab.page, &tab.editor) {
                (_, Some(editor)) => content.child(editor.clone()),
                // The database answers in about a millisecond, thus a loading note shows nothing.
                (Some(_), None) => content,
                (None, None) => content
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(TEXT_BODY)
                    .text_color(palette.content_tertiary)
                    .child("No page is open"),
            }
        };
        div()
            .id("page")
            .flex_1()
            // Lets the page get narrower than its content when the window is small.
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_base)
            .child(self.tab_bar(cx))
            // Under the tabs: the open note on the left, and the side peek on the right.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    // The drag of the edge of the side peek. The row and the side peek have the
                    // same right edge.
                    .on_drag_move(cx.listener(|this, event, _, cx| {
                        this.resize_side_peek(event, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(self.page_bar(cx))
                            .child(content.test_support()),
                    )
                    .children(self.side_peek(cx)),
            )
            .test_support()
    }
}
