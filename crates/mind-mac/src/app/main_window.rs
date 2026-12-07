//! What: the root view of the main window, with the sidebar on the left and the page on the right.
//! Why: the commands that apply to the whole window, such as the settings, need one owner, and
//! the sidebar and the page need one view that joins them.
//! How: the view handles those commands, draws its two parts in a row, and the settings and the
//! frame meter over them. When the sidebar tells it to open a note, it tells the page.

#[cfg(feature = "frame-meter")]
use std::path::PathBuf;

use gpui_kit::{Entity, FocusHandle, Subscription, Window, div, prelude::*};
use mind_core::Store;

#[cfg(feature = "frame-meter")]
use crate::{app::actions::ToggleFrameMeter, frame_meter::FrameMeter};
use crate::{
    app::{
        Paths,
        actions::{CloseSettings, OpenSettings},
    },
    page::{PageEvent, PageView},
    settings::Settings,
    sidebar::{OpenPage, Sidebar},
    theme::{TEXT_UI, Theme, ThemeChoice},
};

/// The root view of the main window.
pub struct MainWindow {
    /// Commands go to the focused view. With no other view to focus, the window focuses this one.
    focus: FocusHandle,
    sidebar: Entity<Sidebar>,
    page: Entity<PageView>,
    /// The settings while they are open. When they are closed, they do not exist.
    settings: Option<Entity<Settings>>,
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
    /// The listener for clicks on the notes in the sidebar.
    _open_page: Subscription,
    /// The listener for changes of the active note, and for notes that go to the Trash.
    _page_events: Subscription,
}

impl MainWindow {
    /// Makes the view, applies the theme, loads the notes from `store`, turns on the frame
    /// meter, and focuses the window.
    pub fn new(paths: Paths, store: &Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Only the frame meter uses a path yet.
        #[cfg(not(feature = "frame-meter"))]
        let _ = paths;
        Theme::apply(ThemeChoice::default(), window, cx);
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            let choice = Theme::global(cx).choice();
            if choice == ThemeChoice::System {
                Theme::apply(choice, window, cx);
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
        let sidebar = cx.new(|cx| Sidebar::new(store, cx));
        let page = cx.new(|cx| PageView::new(store, cx));
        let open_page = cx.subscribe(&sidebar, |this, _, OpenPage(page), cx| {
            let page = page.clone();
            this.page.update(cx, |view, cx| view.open(page, cx));
        });
        let page_events = cx.subscribe(&page, |this, _, &event, cx| {
            this.sidebar.update(cx, |sidebar, cx| match event {
                PageEvent::Selected(id) => sidebar.select(id, cx),
                PageEvent::Trashed(id) => sidebar.remove(id, cx),
            });
        });
        Self {
            focus,
            sidebar,
            page,
            settings: None,
            // `cx.new` makes a view that GPUI owns. The window keeps a handle to it.
            #[cfg(feature = "frame-meter")]
            frame_meter: Some(cx.new(|cx| FrameMeter::new(paths.frame_log.clone(), window, cx))),
            #[cfg(feature = "frame-meter")]
            frame_log: paths.frame_log,
            _appearance: appearance,
            _focus_lost: focus_lost,
            _open_page: open_page,
            _page_events: page_events,
        }
    }

    fn open_settings(&mut self, _: &OpenSettings, _: &mut Window, cx: &mut Context<Self>) {
        let settings = Settings::default();
        #[cfg(feature = "frame-meter")]
        let settings = settings.with_frame_meter_on(self.frame_meter.is_some());
        self.settings = Some(cx.new(|_| settings));
        // `notify` tells GPUI that this view changed and must draw again.
        cx.notify();
    }

    fn close_settings(&mut self, _: &CloseSettings, _: &mut Window, cx: &mut Context<Self>) {
        self.settings = None;
        cx.notify();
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
        let palette = Theme::global(cx).palette();
        let root = div()
            .id("main-window")
            .track_focus(&self.focus)
            // `cx.listener` connects a command to a method of this view.
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::close_settings))
            .relative()
            .size_full()
            .flex()
            .flex_row()
            // The system font at the UI text size. The parts below inherit them.
            .font_family(".SystemUIFont")
            .text_size(TEXT_UI)
            .text_color(palette.content_primary)
            .bg(palette.bg_base)
            .child(self.sidebar.clone())
            .child(self.page.clone());
        // `children` of an `Option` adds the meter only when it exists. It comes before the
        // settings, thus the settings draw over it.
        #[cfg(feature = "frame-meter")]
        let root = root
            .on_action(cx.listener(Self::toggle_frame_meter))
            .children(self.frame_meter.clone());
        root.children(self.settings.clone())
    }
}
