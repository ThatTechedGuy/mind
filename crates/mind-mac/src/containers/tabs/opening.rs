//! What: This file is responsible for what a tab shows. It opens a note or the Library in a tab, and
//! adds tabs.
//! Why: the sidebar, the search window, the Library, and the side peek all open notes. One copy
//! of the rules opens each note in at most one tab of a window.
//! How: methods of `TabsView`. The database loads a note on its own thread, thus the window does
//! not wait for the disk. Each load has a number, and its answer goes to the tab with that number.
//! A new value of a tab drops the load of the old one, which stops. `open` and `open_library` add a
//! visit to the history of the tab. `show_page` and `show_library` do not, thus a step back or
//! forward uses them also.

use super::*;
use crate::containers::database::DatabaseViewEvent;

impl TabsView {
    /// Shows `page` in the active tab. When a tab already shows it, that tab becomes active, and
    /// the note stays where the user left it.
    pub fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // A line that waits for an earlier open must not show at this one.
        self.reveal = None;
        if let Some(index) = self.tab_of(page.id()) {
            self.activate(index, cx);
            return;
        }
        self.tabs[self.active].history.visit(Visit::Page(page.id()));
        self.show_page(page, window, cx);
    }

    /// Shows `page` in the active tab as `open` does, and then its line `block`, when there is one.
    pub fn open_at(
        &mut self,
        page: Page,
        block: Option<BlockId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = page.id();
        self.open(page, window, cx);
        // The load ends later, thus it finds the line.
        self.reveal = block.map(|block| (id, block));
        // A tab that showed the note already has its editor. Else the load shows the line.
        if let Some(editor) = self.tabs[self.active].editor.clone() {
            self.reveal_in(id, &editor, window, cx);
        }
    }

    /// Shows the line that waits for the note `id` in `editor`, the editor of that note.
    fn reveal_in(
        &mut self,
        id: PageId,
        editor: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((_, block)) = self.reveal.take_if(|(page, _)| *page == id) {
            editor.update(cx, |editor, cx| editor.show_block(block, window, cx));
        }
    }

    /// Shows `page` in the active tab, which keeps its history.
    pub(super) fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.load(page, |theme| theme.palette().bg_base, window, cx);
        self.show(tab, cx);
    }

    /// Puts `tab` in the place of the active tab, which keeps its history.
    fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        let active = &mut self.tabs[self.active];
        let history = mem::take(&mut active.history);
        // The new tab value drops the earlier load of this tab, which stops.
        *active = Tab { history, ..tab };
        self.selected(cx);
    }

    /// Makes a tab, or a side peek, that shows `page`, and loads the note on the database thread.
    /// The load puts an editor view of the note in the tab, on the background that `background`
    /// gives. When the tab closed or shows another note now, the view is not made.
    pub(super) fn load(
        &mut self,
        page: Page,
        background: fn(&Theme) -> Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        if page.is_database() {
            return self.load_database(page, background, window, cx);
        }
        self.loads += 1;
        let (id, load) = (page.id(), self.loads);
        let note = self.library.update(cx, |library, cx| library.open(id, cx));
        let library = self.library.read(cx);
        let edited = library.edited(id);
        // Another view can show the note, with text that is not saved yet. The load keeps the note
        // open, thus that text stays when the other view closes before the database answers.
        let open_note = library.open_note(id);
        // The page of a row shows its fields. When no view shows the database, it loads also.
        let database = library.database_of(id);
        let open_database = database.and_then(|id| library.open_database(id));
        let content = database
            .filter(|_| open_database.is_none())
            .map(|id| library.load_database(id));
        // `spawn_in` gives the task the window, which the title input needs.
        let loading = cx.spawn_in(window, async move |this, cx| {
            match note.await {
                Ok((page, document)) => {
                    // The bar needs this time only, thus a failed read leaves it empty.
                    let edited = edited.await.ok();
                    // With no fields, the user can still read and edit the text.
                    let content = match content {
                        Some(content) => content.await.map_or_else(
                            |error| {
                                let what = "Mind could not load the fields of the page";
                                let _ = this.update(cx, |_, cx| alert::show(what, &error, cx));
                                None
                            },
                            Some,
                        ),
                        None => None,
                    };
                    // `update` fails only when the tabs area is gone. Then there is nothing to show.
                    let _ = this.update_in(cx, |this, window, cx| {
                        if this.loading_tab(load).is_none() {
                            return;
                        }
                        let note = this
                            .library
                            .update(cx, |library, cx| library.note(id, document, cx));
                        let note_edits = cx.subscribe(&note, move |this, note, edit, cx| {
                            // A new title in a link is no edit of the note.
                            let Edited { by, .. } = edit;
                            if *by != note.entity_id() {
                                this.edited(load, cx);
                            }
                        });
                        let library = this.library.read(cx);
                        // A rename since the read is in the library, and not in the answer.
                        let page = library.page(id).cloned().unwrap_or(page);
                        let library = this.library.clone();
                        let editor = cx.new(|cx| {
                            EditorView::new(&page, note, library, background, window, cx)
                        });
                        let title_edits =
                            cx.subscribe(&editor, move |this, _, TitleEdited(title), cx| {
                                this.library
                                    .update(cx, |library, cx| library.rename(id, title, cx));
                            });
                        let links = cx.subscribe_in(
                            &editor,
                            window,
                            move |this, _, OpenPage(page), window, cx| {
                                let open = DatabaseViewEvent::Open(page.clone());
                                this.open_row(load, open, window, cx);
                            },
                        );
                        let databases = cx.subscribe_in(
                            &editor,
                            window,
                            move |this, _, _: &MakeDatabase, window, cx| {
                                this.create_database(id, load, window, cx);
                            },
                        );
                        let Some(tab) = this.loading_tab(load) else {
                            return;
                        };
                        tab.page = Some(page);
                        tab.editor = Some(editor.clone());
                        tab._editor_events = Some([title_edits, links, databases]);
                        tab.edited = edited;
                        tab._note_edits = Some(note_edits);
                        let database = open_database.or_else(|| {
                            let library = this.library.clone();
                            content.map(|content| {
                                library.update(cx, |library, cx| library.database(content, cx))
                            })
                        });
                        if let Some(database) = database {
                            this.show_fields((id, load), database, &editor, window, cx);
                        }
                        this.reveal_in(id, &editor, window, cx);
                        cx.notify();
                    });
                }
                Err(error) => {
                    let _ = this.update(cx, |_, cx| {
                        alert::show("Mind could not open the note", &error, cx);
                    });
                }
            }
            drop(open_note);
        });
        Tab {
            page: Some(page),
            load,
            _loading: Some(loading),
            ..Tab::default()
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
            let mut history = TabHistory::default();
            history.visit(Visit::Page(page.id()));
            let tab = self.load(page, |theme| theme.palette().bg_base, window, cx);
            index += 1;
            self.tabs.insert(index, Tab { history, ..tab });
        }
        cx.notify();
    }

    /// Shows the Library in the active tab. When a tab already shows it, that tab becomes
    /// active.
    pub fn open_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.tab_with(|tab| tab.library_screen.is_some()) {
            self.activate(index, cx);
            return;
        }
        self.tabs[self.active].history.visit(Visit::Library);
        self.show_library(window, cx);
    }

    /// Shows the Library in the active tab, which keeps its history.
    pub(super) fn show_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let tab = Tab {
            library_screen: Some(screen),
            _library_screen_events: Some(events),
            ..Tab::default()
        };
        self.show(tab, cx);
    }

    /// Adds an empty tab on the right of the active tab, as in Notion, makes it active, and asks
    /// for the search window.
    pub fn new_tab(&mut self, cx: &mut Context<Self>) {
        self.tabs.insert(self.active + 1, Tab::default());
        self.activate(self.active + 1, cx);
        cx.emit(TabsEvent::NewTab);
    }
}
