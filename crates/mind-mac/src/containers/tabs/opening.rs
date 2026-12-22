//! What: This file is responsible for what a tab shows. It opens a note or the Library in a tab, and
//! adds tabs.
//! Why: the sidebar, the search window, the Library, and the side peek all open notes. One copy
//! of the rules keeps each note in at most one tab of a window.
//! How: methods of `TabsView`. The database loads a note on its own thread, thus the window does
//! not wait for the disk. A new value of a tab drops the load of the old one, which stops.

use super::*;

impl TabsView {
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
    pub(super) fn load(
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

    /// Adds an empty tab on the right of the active tab, as in Notion, makes it active, and asks
    /// for the search window.
    pub fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.tabs.insert(self.active + 1, Tab::default());
        self.activate(self.active + 1, cx);
        cx.emit(TabsEvent::NewTab);
    }
}
