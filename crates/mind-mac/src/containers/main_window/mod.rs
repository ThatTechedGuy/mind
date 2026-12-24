//! What: This file is responsible for the state of the main window, the root view. The window has the
//! sidebar on the left and the tabs on the right.
//! Why: the commands that apply to the whole window, such as the settings, need one owner, and
//! the sidebar and the tabs need one view that joins them.
//! How: `MainWindow::open` opens a window with this view. The view handles those commands,
//! draws its two parts in a row, and a panel over them, such as the settings. When the sidebar tells
//! it to open a note, it tells the tabs, or opens a new window with the same library. When the tabs
//! add a tab, or the user clicks "Search" in the sidebar, the view opens the search window over the
//! app, and shows the page that the user picks in the active tab.
//!
//! The view also owns the width of the sidebar and whether it shows. A button next to the
//! window buttons hides and shows the sidebar. A drag of the right edge of the sidebar changes
//! its width. The tabs area gets each change, because the width of its tabs comes from it.
//!
//! This file opens a window, listens to its parts, and keeps the Undo bar. `commands` does the
//! commands, and `render` draws the window.

mod commands;
mod render;

use std::time::Duration;

use gpui_kit::{
    AnyView, AnyWindowHandle, App, Bounds, Entity, FocusHandle, Rems, Result, Subscription, Task,
    TitlebarOptions, Window, WindowBounds, WindowOptions, point, prelude::*,
};
use mind_core::{AssistantChange, Page, PeopleService};

use crate::{
    app::Paths,
    components::UNTITLED,
    containers::{
        search_window::SearchWindow,
        sidebar::{Sidebar, SidebarEvent},
        tabs::{TabsEvent, TabsView},
    },
    services::{
        alert,
        library::{Library, LibraryEvent},
        sync::Syncing,
    },
    theme::{
        REM_SIZE, SIDEBAR_WIDTH, TOP_BAR_HEIGHT, TRAFFIC_LIGHTS, Theme, ThemeMode, WINDOW_MIN_SIZE,
        WINDOW_SIZE,
    },
};

/// How long the Undo bar shows after a move or a move to the Trash.
const UNDO_TIME: Duration = Duration::from_secs(8);

/// The time between two looks for an active window, while the user is in another app.
const ACTIVE_EACH: Duration = Duration::from_millis(500);

/// The value that a drag of the edge of the sidebar carries.
struct ResizeSidebar;

/// The open panel: the settings, the history of a page, the Trash, or the list of the shortcuts.
struct Panel {
    view: AnyView,
    /// The keyboard focus around the panel.
    focus: FocusHandle,
    /// The part that had the focus before the panel.
    before: Option<FocusHandle>,
    /// The listener that keeps the focus in the panel.
    _focus_out: Subscription,
}

/// The root view of the main window.
pub struct MainWindow {
    /// The files of the app, for a new window.
    paths: Paths,
    /// The notes of the app, for a new window.
    library: Entity<Library>,
    /// The sync of the notes, which all the windows share.
    sync: Entity<Syncing>,
    /// Commands go to the focused view. With no other view to focus, the window focuses this one.
    focus: FocusHandle,
    sidebar: Entity<Sidebar>,
    /// The width of the sidebar. It stays when the sidebar is hidden, thus the sidebar comes
    /// back with the same width.
    sidebar_width: Rems,
    /// Whether the sidebar shows.
    sidebar_open: bool,
    tabs: Entity<TabsView>,
    /// The panel over the window, while one is open.
    panel: Option<Panel>,
    /// The search window of a new tab while it is open, and the listener for its events.
    search: Option<(Entity<SearchWindow>, Subscription)>,
    /// The text of the Undo bar after a move or a move to the Trash in this window, and the timer
    /// that hides it. To drop the timer stops it.
    undo: Option<(String, Task<()>)>,
    /// The listener for moves and moves to the Trash, for the Undo bar.
    _library_events: Subscription,
    /// The listener for changes of the macOS appearance. To drop it stops the listener,
    /// thus the view keeps it. The `_` tells Rust that no code reads it.
    _appearance: Subscription,
    /// The listener that gives focus back to the window when the focused element goes away.
    _focus_lost: Subscription,
    /// The listener for the notes that the sidebar opens.
    _sidebar_events: Subscription,
    /// The listener for changes of the active note.
    _tabs_events: Subscription,
}

impl MainWindow {
    /// Makes the view of the notes in `library` with their sync `sync`, and focuses the window. When `page`
    /// is given, its tab shows it.
    pub fn new(
        paths: Paths,
        library: Entity<Library>,
        sync: Entity<Syncing>,
        page: Option<Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let settings = Theme::global(cx).settings();
            if settings.mode == ThemeMode::System {
                Theme::apply(settings, window.appearance(), cx);
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // A command goes to the focused element and up to its parents. When the focused element
        // goes away, such as a switch in a settings tab that closes, nothing has focus and no
        // command reaches this view. Thus the open panel or the view takes the focus back.
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            let panel = this.panel.as_ref().map(|panel| &panel.focus);
            window.focus(panel.unwrap_or(&this.focus), cx);
        });
        let sidebar = cx.new(|cx| Sidebar::new(library.clone(), sync.clone(), cx));
        let tabs = cx.new(|cx| TabsView::new(library.clone(), SIDEBAR_WIDTH, window, cx));
        // `subscribe_in` gives the listener the window, which the tabs and the title input need.
        let sidebar_events = cx.subscribe_in(&sidebar, window, |this, _, event, window, cx| {
            match event.clone() {
                SidebarEvent::Search => this.open_search("Search…", window, cx),
                SidebarEvent::Open(page) => {
                    this.tabs.update(cx, |view, cx| view.open(page, window, cx));
                }
                SidebarEvent::OpenInNewTab(page) => {
                    this.tabs
                        .update(cx, |view, cx| view.open_in_new_tab(page, window, cx));
                }
                SidebarEvent::OpenInSidePeek(page) => {
                    this.tabs
                        .update(cx, |view, cx| view.open_in_side_peek(page, window, cx));
                }
                SidebarEvent::OpenLibrary => {
                    this.tabs
                        .update(cx, |view, cx| view.open_library(window, cx));
                }
                SidebarEvent::OpenInNewWindow(page) => this.open_window(Some(page), cx),
            }
        });
        let tabs_events =
            cx.subscribe_in(&tabs, window, |this, _, event, window, cx| match event {
                TabsEvent::Selected(id) => {
                    this.sidebar
                        .update(cx, |sidebar, cx| sidebar.select(*id, cx));
                }
                TabsEvent::NewTab => this.open_search("Open in new tab…", window, cx),
                TabsEvent::OpenInNewWindow(page) => this.open_window(Some(page.clone()), cx),
            });
        let library_events = cx.subscribe_in(
            &library,
            window,
            |this, library, event, window, cx| match event {
                LibraryEvent::Trashed(ids) => {
                    let message = match ids.len() {
                        1 => "Moved to the Trash".to_owned(),
                        count => format!("Moved {count} pages to the Trash"),
                    };
                    this.show_undo(message, window, cx);
                }
                LibraryEvent::Moved => this.show_undo("Moved the page".to_owned(), window, cx),
                LibraryEvent::FavouriteMoved => {
                    this.show_undo("Moved the favourite".to_owned(), window, cx);
                }
                // The step of the bar can be gone: its pages left the Trash from the Trash screen.
                LibraryEvent::Restored | LibraryEvent::Deleted => {
                    if !this.library.read(cx).can_undo() {
                        this.undo = None;
                        cx.notify();
                    }
                }
                LibraryEvent::AssistantChanged(change) => {
                    let message = assistant_message(change, library.read(cx));
                    this.show_undo(message, window, cx);
                }
                LibraryEvent::Renamed(..) | LibraryEvent::NoteSaved | LibraryEvent::Reloaded(_) => {
                }
            },
        );
        if let Some(note) = page {
            tabs.update(cx, |view, cx| view.open(note, window, cx));
        }
        Self {
            paths: paths.clone(),
            library,
            sync,
            focus,
            sidebar,
            sidebar_width: SIDEBAR_WIDTH,
            sidebar_open: true,
            tabs,
            panel: None,
            search: None,
            undo: None,
            _library_events: library_events,
            _appearance: appearance,
            _focus_lost: focus_lost,
            _sidebar_events: sidebar_events,
            _tabs_events: tabs_events,
        }
    }

    /// Opens one more main window on the notes in `library`. All the windows share the
    /// library and its sync `sync`, thus they share one database and show the same notes. When `page` is
    /// given, its tab shows it. The task ends when the window is open.
    pub fn open(
        paths: Paths,
        library: Entity<Library>,
        sync: Entity<Syncing>,
        page: Option<Page>,
        cx: &mut App,
    ) -> Task<Result<(AnyWindowHandle, Entity<MainWindow>)>> {
        let mut bounds = Bounds::centered(None, WINDOW_SIZE, cx);
        // As on macOS, each new window is a little lower and to the right, thus it does not hide
        // the window under it exactly.
        let step = TOP_BAR_HEIGHT.to_pixels(REM_SIZE);
        bounds.origin += point(step, step) * cx.windows().len() as f32;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(WINDOW_MIN_SIZE),
            // As in Notion, the sidebar goes up to the top edge and the window buttons sit on it.
            titlebar: Some(TitlebarOptions {
                title: Some("Mind".into()),
                appears_transparent: true,
                traffic_light_position: Some(TRAFFIC_LIGHTS),
            }),
            // `..` takes all the other fields from the default options.
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Self::new(paths, library, sync, page, window, cx))
        })
    }

    /// The tabs area of the window.
    pub fn tabs(&self) -> &Entity<TabsView> {
        &self.tabs
    }

    /// Opens a new window with the same library. It shows `page`, or an empty tab.
    fn open_window(&self, page: Option<Page>, cx: &mut Context<Self>) {
        let (paths, library, sync) = (self.paths.clone(), self.library.clone(), self.sync.clone());
        // The new window opens after this update, because GPUI updates one window at a time.
        cx.defer(move |cx| {
            let window = Self::open(paths, library, sync, page, cx);
            cx.spawn(async move |cx| {
                if let Err(error) = window.await {
                    cx.update(|cx| {
                        alert::show("Mind could not open a new window", error.as_ref(), cx)
                    });
                }
            })
            .detach();
        });
    }

    /// Shows the Undo bar with `message`, for some seconds. After a change of an assistant, the user can be in
    /// another app: the time starts when a window is active again. Only the window of the user shows it:
    /// all the windows share the library, thus all get the event. The bar of another window goes
    /// away, because Undo takes back only the last step.
    fn show_undo(&mut self, message: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let here = window.window_handle();
        if cx.active_window().is_some_and(|active| active != here) {
            self.undo = None;
            return;
        }
        let hide = cx.spawn(async move |this, cx| {
            let timer = |time| cx.background_executor().timer(time);
            while cx.update(|cx| cx.active_window().is_none()) {
                timer(ACTIVE_EACH).await;
            }
            timer(UNDO_TIME).await;
            let _ = this.update(cx, |this, cx| {
                this.undo = None;
                cx.notify();
            });
        });
        self.undo = Some((message, hide));
    }

    /// Takes the last step back, after a click on Undo in the bar, and hides the bar.
    fn undo_step(&mut self, cx: &mut Context<Self>) {
        self.undo = None;
        self.library.update(cx, |library, cx| library.undo(cx));
        cx.notify();
    }

    /// The people service of the notes that this window shows.
    pub(crate) fn people_service<'a>(&self, cx: &'a App) -> &'a PeopleService {
        self.library.read(cx).people_service()
    }
}

/// The text of the bar after `change`, such as "Claude Code changed “Plan”".
fn assistant_message(change: &AssistantChange, library: &Library) -> String {
    let author = &change.author;
    match change.pages[..] {
        [page] => match library.page(page).map(Page::title) {
            Some("") => format!("{author} changed “{UNTITLED}”"),
            Some(title) => format!("{author} changed “{title}”"),
            // The change moved it to the Trash.
            None => format!("{author} changed 1 page"),
        },
        [] => format!("{author} changed the settings"),
        ref pages => format!("{author} changed {} pages", pages.len()),
    }
}
