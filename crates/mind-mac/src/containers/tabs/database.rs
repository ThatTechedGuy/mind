//! What: This file is responsible for a database in a tab or in the side peek. It loads the database,
//! puts its view in the tab, and opens the rows that the user picks in it.
//! Why: a database is a page, thus the sidebar, the search, and the history open it as a note. Only
//! the view in the tab is different.
//! How: `load` calls `load_database` for a page that is a database. The database thread reads the
//! content, and the library gives the `OpenDatabase` that all the views share. The load has a number, as
//! the load of a note has. When the answer takes long, the tab says so, and after an error it has a button
//! that tries again. A row is a note, and `show_fields` puts its fields under its title. `open_row`
//! opens a row, a link, or a backlink in the side peek when the event asks for it, or when it comes from
//! the side peek. Else it opens in the tab.

use gpui_kit::component::button::Button;

use super::*;
use crate::{
    containers::database::{DatabaseView, DatabaseViewEvent, RowFields},
    services::{database::OpenDatabase, library::Section},
    theme::SPACE_M,
};

/// The time before a tab says that its database loads. An answer comes in a few milliseconds, thus a text
/// from the start would only flash.
const SLOW: Duration = Duration::from_millis(300);

/// What a tab shows in the place of its database.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Wait {
    /// Nothing: the answer comes soon, or the tab has no database.
    #[default]
    Nothing,
    /// That the database loads, because the file is busy.
    Loading,
    /// That the database did not load, and a button that tries again.
    Failed,
}

impl TabsView {
    /// Makes a tab, or a side peek, that shows the database `page` on the background that `background`
    /// gives, and loads its content on the database thread.
    pub(super) fn load_database(
        &mut self,
        page: Page,
        background: fn(&Theme) -> Rgba,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Tab {
        self.loads += 1;
        let (id, load) = (page.id(), self.loads);
        // The page counts as opened now, and a rename in another place can have changed its title.
        let opened = self.library.update(cx, |library, cx| library.open(id, cx));
        let library = self.library.read(cx);
        let content = library.load_database(id);
        let edited = library.edited(id);
        // The open database stays for this view when another view closes before the answer, thus an
        // older content does not take its place.
        let open_database = library.open_database(id);
        let slow = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SLOW).await;
            // `update` fails only when the tabs area is gone.
            let _ = this.update(cx, |this, cx| this.set_wait(load, Wait::Loading, cx));
        });
        let loading = cx.spawn_in(window, async move |this, cx| {
            let loaded = async { Ok((opened.await?.0, content.await?)) }.await;
            // This stops the timer.
            drop(slow);
            match loaded {
                Ok((page, content)) => {
                    let edited = edited.await.ok();
                    // `update_in` fails only when the tabs area is gone.
                    let _ = this.update_in(cx, |this, window, cx| {
                        if this.loading_tab(load).is_none() {
                            return;
                        }
                        let library = this.library.clone();
                        let database =
                            library.update(cx, |library, cx| library.database(content, cx));
                        let page = library.read(cx).page(id).cloned().unwrap_or(page);
                        let view = cx.new(|cx| {
                            DatabaseView::new(
                                page.title(),
                                database,
                                library,
                                background,
                                window,
                                cx,
                            )
                        });
                        let events =
                            cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
                                this.open_row(load, event.clone(), window, cx);
                            });
                        let Some(tab) = this.loading_tab(load) else {
                            return;
                        };
                        tab.page = Some(page);
                        tab.database = Some(view);
                        tab._database_events = Some(events);
                        tab.edited = edited;
                        cx.notify();
                    });
                }
                Err(error) => {
                    let error: mind_core::Error = error;
                    let _ = this.update(cx, |this, cx| {
                        this.set_wait(load, Wait::Failed, cx);
                        alert::show("Mind could not open the database", &error, cx);
                    });
                }
            }
            drop(open_database);
        });
        Tab {
            page: Some(page),
            load,
            _loading: Some(loading),
            ..Tab::default()
        }
    }

    /// Shows `wait` in the tab of the load `load`.
    fn set_wait(&mut self, load: u64, wait: Wait, cx: &mut Context<Self>) {
        if let Some(tab) = self.loading_tab(load) {
            tab.wait = wait;
            cx.notify();
        }
    }

    /// The text in the place of the database of `tab`, when it loads for long or did not load.
    pub(super) fn database_wait(
        &self,
        tab: &Tab,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let load = tab.load;
        let text = match tab.wait {
            _ if tab.database.is_some() => return None,
            Wait::Nothing => return None,
            Wait::Loading => "Loading…",
            Wait::Failed => "This database did not load",
        };
        let again = (tab.wait == Wait::Failed).then(|| {
            Button::new("database-load-again")
                .label("Try again")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.load_again(load, window, cx);
                }))
        });
        Some(
            div()
                .id("database-wait")
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(SPACE_M)
                .text_size(TEXT_BODY)
                .text_color(Theme::global(cx).palette().content_tertiary)
                .child(text)
                .children(again)
                .test_support()
                .aria_label(text),
        )
    }

    /// Loads the database of the load `load` again. The tab keeps its history.
    fn load_again(&mut self, load: u64, window: &mut Window, cx: &mut Context<Self>) {
        let in_peek = self.peek.as_ref().is_some_and(|peek| peek.load == load);
        let background = match in_peek {
            true => Theme::side_peek_background,
            false => |theme: &Theme| theme.palette().bg_base,
        };
        let Some(page) = self.loading_tab(load).and_then(|tab| tab.page.clone()) else {
            return;
        };
        let new = self.load_database(page, background, window, cx);
        if let Some(tab) = self.loading_tab(load) {
            *tab = Tab {
                history: mem::take(&mut tab.history),
                path: tab.path.clone(),
                ..new
            };
        }
        cx.notify();
    }

    /// Puts the fields of the row `row` of `database` under the title of its page in `editor`. The tab of
    /// the load `load` opens the pages that the fields link to.
    pub(super) fn show_fields(
        &mut self,
        (row, load): (PageId, u64),
        database: Entity<OpenDatabase>,
        editor: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let library = self.library.clone();
        let fields = cx.new(|cx| RowFields::new(row, database, library, cx));
        let events = cx.subscribe_in(&fields, window, move |this, _, event, window, cx| {
            this.open_row(load, event.clone(), window, cx);
        });
        editor.update(cx, |editor, cx| {
            let focus = fields.focus_handle(cx);
            editor.set_under_title(fields.into(), focus, cx);
        });
        if let Some(tab) = self.loading_tab(load) {
            tab._row_events = Some(events);
        }
    }

    /// Makes a database inside the note `note`, after "/database" in the note of the load `load`, and
    /// opens it in the place of the note.
    pub(super) fn create_database(
        &mut self,
        note: PageId,
        load: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (tabs, window) = (cx.weak_entity(), window.window_handle());
        self.library.update(cx, |library, cx| {
            library.create_database(Some(note), Section::Private, cx, move |page, cx| {
                // This fails only when the window is gone. The database stays in the tree.
                let _ = window.update(cx, |_, window, cx| {
                    let _ = tabs.update(cx, |this, cx| {
                        this.open_row(load, DatabaseViewEvent::Open(page), window, cx);
                    });
                });
            });
        });
    }

    /// Opens a page from the page of the load `load`: a row, a link, or a backlink. In the side peek, it
    /// takes the place of that page.
    pub(super) fn open_row(
        &mut self,
        load: u64,
        event: DatabaseViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_peek = self.peek.as_ref().is_some_and(|peek| peek.load == load);
        match event {
            DatabaseViewEvent::Open(page) if !in_peek => self.open(page, window, cx),
            DatabaseViewEvent::Open(page) | DatabaseViewEvent::OpenInSidePeek(page) => {
                self.open_in_side_peek(page, window, cx);
            }
        }
    }
}
