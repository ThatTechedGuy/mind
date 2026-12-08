//! What: the root view of the main window, with the sidebar on the left and the tabs on the
//! right.
//! Why: the commands that apply to the whole window, such as the settings, need one owner, and
//! the sidebar and the tabs need one view that joins them.
//! How: the view handles those commands, draws its two parts in a row, and the settings and the
//! frame meter over them. When the sidebar tells it to open a note, it tells the tabs, or opens
//! a new window with the same library. When the tabs add a tab, or the user clicks "Search"
//! in the sidebar, the view opens the search window over the app, and shows the page that the
//! user picks in the active tab.
//!
//! The view also owns the width of the sidebar and whether it shows. A button next to the
//! window buttons hides and shows the sidebar. A drag of the right edge of the sidebar changes
//! its width. The tabs area gets each change, because the width of its tabs comes from it.

#[cfg(feature = "frame-meter")]
use std::path::PathBuf;

use gpui_kit::{
    App, DragMoveEvent, Entity, FocusHandle, Pixels, Subscription, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        resizable::HandleEdge,
    },
    div,
    prelude::*,
    px,
};
use mind_core::{Page, PeopleService};

#[cfg(feature = "frame-meter")]
use crate::{app::commands::ToggleFrameMeter, containers::frame_meter::FrameMeter};
use crate::{
    app::{
        self, Paths,
        commands::{CloseSettings, CloseSidePeek, OpenSettings, RenameNote},
    },
    components::resize_edge::{dragged_width, resize_edge},
    containers::{
        search_window::{SearchEvent, SearchWindow},
        settings::Settings,
        sidebar::{Sidebar, SidebarEvent},
        tabs::{TabsEvent, TabsView},
    },
    services::library::Library,
    theme::{
        SIDEBAR_BUTTON_X, SIDEBAR_MAX_WIDTH, SIDEBAR_WIDTH, TAB_BAR_HEIGHT, TEXT_UI, Texture,
        Theme, ThemeMode,
    },
};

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
    sidebar_width: Pixels,
    /// Whether the sidebar shows.
    sidebar_open: bool,
    tabs: Entity<TabsView>,
    /// The settings while they are open. When they are closed, they do not exist.
    settings: Option<Entity<Settings>>,
    /// The search window of a new tab while it is open, and the listener for its events.
    search: Option<(Entity<SearchWindow>, Subscription)>,
    /// The log of the frame meter.
    #[cfg(feature = "frame-meter")]
    frame_log: PathBuf,
    /// The frame meter while it is on. When it is off, it does not exist.
    #[cfg(feature = "frame-meter")]
    frame_meter: Option<Entity<FrameMeter>>,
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
    /// Makes the view of the notes in `library`, turns on the frame meter, and focuses the
    /// window. When `page` is given, its tab shows it.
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
            // `cx.new` makes a view that GPUI owns. The window keeps a handle to it.
            #[cfg(feature = "frame-meter")]
            frame_meter: Some(cx.new(|cx| FrameMeter::new(paths.frame_log.clone(), window, cx))),
            #[cfg(feature = "frame-meter")]
            frame_log: paths.frame_log,
            _appearance: appearance,
            _focus_lost: focus_lost,
            _sidebar_events: sidebar_events,
            _tabs_events: tabs_events,
        }
    }

    /// Opens a new window with the same library that shows `page`.
    fn open_in_new_window(&self, page: Page, cx: &mut Context<Self>) {
        let (paths, library) = (self.paths.clone(), self.library.clone());
        // The new window opens after this update, because GPUI updates one window at a time.
        cx.defer(move |cx| {
            if let Err(error) = app::new_window(paths, library, Some(page), cx) {
                eprintln!("mind: the window did not open: {error:#}");
            }
        });
    }

    /// The people service of the notes that this window shows.
    pub(crate) fn people_service<'a>(&self, cx: &'a App) -> &'a PeopleService {
        self.library.read(cx).people_service()
    }

    /// Opens the search window with `hint` in its empty field. The page that the user picks
    /// shows in the active tab: the new tab after `+`, or the current tab after "Search" in
    /// the sidebar.
    fn open_search(&mut self, hint: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        let (pages, people) = (
            library.pages_service().clone(),
            library.people_service().clone(),
        );
        let search = cx.new(|cx| SearchWindow::new(pages, &people, hint, window, cx));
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
        let page = self.library.read(cx).pages_service().create();
        // `spawn_in` gives the task the window, which the title input of the page needs.
        cx.spawn_in(window, async move |this, cx| match page.await {
            Ok(page) => {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.library
                        .update(cx, |library, cx| library.add(page.clone(), cx));
                    this.tabs.update(cx, |view, cx| view.open(page, window, cx));
                });
            }
            Err(error) => eprintln!("mind: the note was not made: {error}"),
        })
        .detach();
    }

    /// Hides the sidebar, or shows it again.
    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        self.sidebar_changed(cx);
    }

    /// Gives the sidebar the width at the pointer, during a drag of its edge, from 240 px to
    /// 480 px. `event` comes from the root, which starts at the left edge of the sidebar.
    fn resize_sidebar(&mut self, event: &DragMoveEvent<ResizeSidebar>, cx: &mut Context<Self>) {
        let width = dragged_width(HandleEdge::Trailing, event)
            .round()
            .clamp(SIDEBAR_WIDTH, SIDEBAR_MAX_WIDTH);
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
            px(0.)
        };
        self.tabs.update(cx, |tabs, cx| tabs.set_left(left, cx));
        cx.notify();
    }

    fn rename_note(&mut self, _: &RenameNote, window: &mut Window, cx: &mut Context<Self>) {
        // The sidebar shows only the newest notes. For an older note, or when the sidebar is
        // hidden, the rename is in the title on the page.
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
        #[cfg(feature = "frame-meter")]
        let meter_on = self.frame_meter.is_some();
        self.settings = Some(cx.new(|cx| {
            let settings = Settings::new(people, window, cx);
            #[cfg(feature = "frame-meter")]
            let settings = settings.with_frame_meter_on(meter_on);
            settings
        }));
        // `notify` tells GPUI that this view changed and must draw again.
        cx.notify();
    }

    fn close_settings(&mut self, _: &CloseSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        cx.notify();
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

    #[cfg(feature = "frame-meter")]
    fn toggle_frame_meter(
        &mut self,
        _: &ToggleFrameMeter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // `take` moves the meter out and leaves `None`. To drop the meter turns it off.
        self.frame_meter = match self.frame_meter.take() {
            Some(_) => None,
            None => {
                let log = self.frame_log.clone();
                Some(cx.new(|cx| FrameMeter::new(log, window, cx)))
            }
        };
        let on = self.frame_meter.is_some();
        if let Some(settings) = &self.settings {
            settings.update(cx, |settings, cx| settings.set_frame_meter_on(on, cx));
        }
        cx.notify();
    }
}

// GPUI calls `render` each time the view must draw again. It returns a tree of elements.
impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let texture = theme.texture();
        let root = div()
            .id("main-window")
            .track_focus(&self.focus)
            // `cx.listener` connects a command to a method of this view.
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::close_settings))
            .on_action(cx.listener(Self::rename_note))
            .on_action(cx.listener(Self::close_side_peek))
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
        // `children` of an `Option` adds the meter only when it exists. It comes before the
        // settings, thus the settings draw over it.
        #[cfg(feature = "frame-meter")]
        let root = root
            .on_action(cx.listener(Self::toggle_frame_meter))
            .children(self.frame_meter.clone());
        root.children(self.search.as_ref().map(|(search, _)| search.clone()))
            .children(self.settings.clone())
            // The texture of the theme comes last, thus it draws over all the app.
            .children(texture.map(Texture::overlay))
    }
}
