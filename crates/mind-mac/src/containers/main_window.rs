//! What: This file is responsible for the root view of the main window. It has the sidebar on the
//! left and the tabs on the right.
//! Why: the commands that apply to the whole window, such as the settings, need one owner, and
//! the sidebar and the tabs need one view that joins them.
//! How: `MainWindow::open` opens a window with this view. The view handles those commands,
//! draws its two parts in a row, and the settings over them. When the sidebar tells it to open
//! a note, it tells the tabs, or opens a new window with the same library. When the tabs add a
//! tab, or the user clicks "Search" in the sidebar, the view opens the search window over the
//! app, and shows the page that the user picks in the active tab.
//!
//! The view also owns the width of the sidebar and whether it shows. A button next to the
//! window buttons hides and shows the sidebar. A drag of the right edge of the sidebar changes
//! its width. The tabs area gets each change, because the width of its tabs comes from it.

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    AnyWindowHandle, App, Axis, Bounds, DragMoveEvent, Entity, FocusHandle, Rems, Result,
    Subscription, Task, TitlebarOptions, Window, WindowBounds, WindowOptions,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        resizable::HandleEdge,
    },
    div, point,
    prelude::*,
    rems,
};
use mind_core::{Page, PeopleService};

use crate::{
    app::{
        Paths,
        commands::{
            CloseSettings, CloseSidePeek, CloseWindow, Minimize, NewTab, OpenSettings, RenameNote,
            ReopenClosedTab, ToggleSidebar, ZoomWindow,
        },
    },
    components::{
        resize_edge::{dragged_size, resize_edge},
        undo_toast::UndoToast,
    },
    containers::{
        search_window::{SearchEvent, SearchWindow},
        settings::Settings,
        sidebar::{Sidebar, SidebarEvent},
        tabs::{TabsEvent, TabsView},
    },
    services::{
        alert,
        library::{Library, LibraryEvent, Section},
    },
    theme::{
        REM_SIZE, SIDEBAR_BUTTON_X, SIDEBAR_MAX_WIDTH, SIDEBAR_WIDTH, TAB_BAR_HEIGHT, TEXT_UI,
        TOP_BAR_HEIGHT, TRAFFIC_LIGHTS, Texture, Theme, ThemeMode, WINDOW_MIN_SIZE, WINDOW_SIZE,
    },
};

/// How long the Undo bar shows after a move or a move to the Trash.
const UNDO_TIME: Duration = Duration::from_secs(8);

/// The value that a drag of the edge of the sidebar carries.
struct ResizeSidebar;

/// The root view of the main window.
pub struct MainWindow {
    /// The files of the app, for a new window.
    paths: Paths,
    /// The notes of the app, for a new window.
    library: Entity<Library>,
    /// Commands go to the focused view. With no other view to focus, the window focuses this one.
    focus: FocusHandle,
    sidebar: Entity<Sidebar>,
    /// The width of the sidebar. It stays when the sidebar is hidden, thus the sidebar comes
    /// back with the same width.
    sidebar_width: Rems,
    /// Whether the sidebar shows.
    sidebar_open: bool,
    tabs: Entity<TabsView>,
    /// The settings while they are open. When they are closed, they do not exist.
    settings: Option<Entity<Settings>>,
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
    /// Makes the view of the notes in `library`, and focuses the window. When `page` is given, its tab shows it.
    pub fn new(
        paths: Paths,
        library: Entity<Library>,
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
        // command reaches this view. Thus the view takes the focus back.
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            window.focus(&this.focus, cx);
        });
        let sidebar = cx.new(|cx| Sidebar::new(library.clone(), cx));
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
                SidebarEvent::OpenInNewWindow(page) => this.open_in_new_window(page, cx),
            }
        });
        let tabs_events =
            cx.subscribe_in(&tabs, window, |this, _, event, window, cx| match event {
                TabsEvent::Selected(id) => {
                    this.sidebar
                        .update(cx, |sidebar, cx| sidebar.select(*id, cx));
                }
                TabsEvent::NewTab => this.open_search("Open in new tab…", window, cx),
                TabsEvent::OpenInNewWindow(page) => this.open_in_new_window(page.clone(), cx),
            });
        let library_events =
            cx.subscribe_in(&library, window, |this, _, event, window, cx| match event {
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
                LibraryEvent::Renamed(..) | LibraryEvent::Restored => {}
            });
        if let Some(note) = page {
            tabs.update(cx, |view, cx| view.open(note, window, cx));
        }
        Self {
            paths: paths.clone(),
            library,
            focus,
            sidebar,
            sidebar_width: SIDEBAR_WIDTH,
            sidebar_open: true,
            tabs,
            settings: None,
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
    /// library, thus they share one database and show the same notes. When `page` is given, its
    /// tab shows it. The task ends when the window is open.
    pub fn open(
        paths: Paths,
        library: Entity<Library>,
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
            cx.new(|cx| Self::new(paths, library, page, window, cx))
        })
    }

    /// The tabs area of the window.
    pub fn tabs(&self) -> &Entity<TabsView> {
        &self.tabs
    }

    /// Opens a new window with the same library that shows `page`.
    fn open_in_new_window(&self, page: Page, cx: &mut Context<Self>) {
        let (paths, library) = (self.paths.clone(), self.library.clone());
        // The new window opens after this update, because GPUI updates one window at a time.
        cx.defer(move |cx| {
            let window = Self::open(paths, library, Some(page), cx);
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

    /// Shows the Undo bar with `message`, for some seconds. Only the window of the user shows it:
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
            cx.background_executor().timer(UNDO_TIME).await;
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

    /// Opens the search window with `hint` in its empty field. The page that the user picks
    /// shows in the active tab: the new tab after `+`, or the current tab after "Search" in
    /// the sidebar.
    fn open_search(&mut self, hint: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let library = self.library.clone();
        let search = cx.new(|cx| SearchWindow::new(library, hint, window, cx));
        let events = cx.subscribe_in(&search, window, |this, _, event, window, cx| {
            match event.clone() {
                SearchEvent::Open(page) => {
                    this.tabs.update(cx, |view, cx| view.open(page, window, cx));
                }
                SearchEvent::CreatePage => this.create_page_in_tab(window, cx),
                SearchEvent::Close => {}
            }
            this.search = None;
            window.focus(&this.focus, cx);
            cx.notify();
        });
        self.search = Some((search, events));
        cx.notify();
    }

    /// Makes a new note, adds it to the sidebar, and shows it in the active tab.
    fn create_page_in_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (handle, tabs) = (window.window_handle(), self.tabs.downgrade());
        self.library.update(cx, |library, cx| {
            library.create(None, Section::Private, cx, move |page, cx| {
                // The title input of the page needs the window.
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = tabs.update(cx, |view, cx| view.open(page, window, cx));
                });
            });
        });
    }

    /// Hides the sidebar, or shows it again.
    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.sidebar_changed(cx);
    }

    /// Gives the sidebar the width at the pointer, during a drag of its edge, from 240 px to
    /// 480 px. `event` comes from the root, which starts at the left edge of the sidebar.
    fn resize_sidebar(&mut self, event: &DragMoveEvent<ResizeSidebar>, cx: &mut Context<Self>) {
        let theme = Theme::global(cx);
        let width = dragged_size(Axis::Horizontal, HandleEdge::Trailing, event)
            .round()
            .clamp(theme.to_px(SIDEBAR_WIDTH), theme.to_px(SIDEBAR_MAX_WIDTH));
        // The width is kept in rems, thus the sidebar keeps its share of the app at each zoom.
        let width = rems(width / theme.rem_size());
        if width != self.sidebar_width {
            self.sidebar_width = width;
            self.sidebar_changed(cx);
        }
    }

    /// Tells the tabs area where it starts now, and draws again.
    fn sidebar_changed(&mut self, cx: &mut Context<Self>) {
        let left = if self.sidebar_open {
            self.sidebar_width
        } else {
            rems(0.)
        };
        self.tabs.update(cx, |tabs, cx| tabs.set_left(left, cx));
        cx.notify();
    }

    fn rename_note(&mut self, _: &RenameNote, window: &mut Window, cx: &mut Context<Self>) {
        // When a page above the note is closed in the tree, or when the sidebar is hidden, the
        // rename is in the title on the page.
        let in_row = self.sidebar_open
            && self
                .sidebar
                .update(cx, |sidebar, cx| sidebar.rename_open_note(window, cx));
        if !in_row {
            self.tabs
                .update(cx, |view, cx| view.rename_active(window, cx));
        }
    }

    fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        let people = self.library.read(cx).people_service().clone();
        self.settings = Some(cx.new(|cx| Settings::new(people, window, cx)));
        // The settings draw over the note, thus the keys must not go to the note. The full view
        // of an artifact closes when the editor loses the focus, because it would draw over them.
        window.focus(&self.focus, cx);
        // `notify` tells GPUI that this view changed and must draw again.
        cx.notify();
    }

    fn close_settings(&mut self, _: &CloseSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        cx.notify();
    }

    fn new_tab(&mut self, _: &NewTab, _: &mut Window, cx: &mut Context<Self>) {
        self.tabs.update(cx, |tabs, cx| tabs.new_tab(cx));
    }

    fn reopen_closed_tab(
        &mut self,
        _: &ReopenClosedTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tabs
            .update(cx, |tabs, cx| tabs.reopen_closed_tab(window, cx));
    }

    fn close_side_peek(&mut self, _: &CloseSidePeek, _: &mut Window, cx: &mut Context<Self>) {
        let closed = self
            .tabs
            .update(cx, |tabs, cx| tabs.close_side_peek_on_escape(cx));
        // With no side peek, another view can use Esc.
        if !closed {
            cx.propagate();
        }
    }
}

// GPUI calls `render` each time the view must draw again. It returns a tree of elements.
impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let texture = theme.texture();
        // Each size of the app is in rems, thus the rem of the zoom scales all of it.
        window.set_rem_size(theme.rem_size());
        let root = div()
            .id("main-window")
            .track_focus(&self.focus)
            // `cx.listener` connects a command to a method of this view.
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::close_settings))
            .on_action(cx.listener(Self::rename_note))
            .on_action(cx.listener(Self::close_side_peek))
            .on_action(cx.listener(Self::new_tab))
            .on_action(cx.listener(Self::reopen_closed_tab))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .relative()
            .size_full()
            .flex()
            .flex_row()
            // The UI font of the theme at the UI text size. The parts below inherit them.
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .text_color(palette.content_primary)
            .bg(palette.bg_base)
            .on_drag_move(cx.listener(|this, event, _, cx| this.resize_sidebar(event, cx)))
            .when(self.sidebar_open, |this| {
                this.child(
                    div()
                        .relative()
                        .flex_none()
                        .w(self.sidebar_width)
                        .h_full()
                        .child(self.sidebar.clone())
                        .child(resize_edge(
                            "sidebar-edge",
                            Axis::Horizontal,
                            HandleEdge::Trailing,
                            ResizeSidebar,
                        )),
                )
            })
            .child(self.tabs.clone())
            .child(
                // Next to the window buttons, in the middle of the height of the tab bar.
                div()
                    .absolute()
                    .top_0()
                    .left(SIDEBAR_BUTTON_X)
                    .h(TAB_BAR_HEIGHT)
                    .flex()
                    .items_center()
                    // A click on the button must not also reach the tab bar under it, which
                    // moves the window.
                    .occlude()
                    .child(
                        Button::new("toggle-sidebar")
                            .ghost()
                            .small()
                            .icon(IconName::PanelLeft)
                            .tooltip(if self.sidebar_open {
                                "Hide sidebar"
                            } else {
                                "Show sidebar"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                    ),
            );
        root.children(self.search.as_ref().map(|(search, _)| search.clone()))
            .children(self.settings.clone())
            .children(self.undo.as_ref().map(|(message, _)| {
                let this = cx.entity().downgrade();
                UndoToast {
                    message: message.clone(),
                    on_undo: Rc::new(move |_, cx| {
                        let _ = this.update(cx, |this, cx| this.undo_step(cx));
                    }),
                }
            }))
            // The texture of the theme comes last, thus it draws over all the app.
            .children(texture.map(Texture::overlay))
    }
}
