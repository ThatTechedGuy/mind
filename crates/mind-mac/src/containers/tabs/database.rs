//! What: This file is responsible for a database in a tab or in the side peek. It loads the database,
//! puts its view in the tab, and opens the rows that the user picks in it.
//! Why: a database is a page, thus the sidebar, the search, and the history open it as a note. Only
//! the view in the tab is different.
//! How: `load` calls `load_database` for a page that is a database. The database thread reads the
//! content, and the library gives the `OpenDatabase` that all the views share. The load has a number, as
//! the load of a note has. A row opens where its database is: in the tab, or in the side peek.

use super::*;
use crate::containers::database::{DatabaseView, DatabaseViewEvent};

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
        let library = self.library.read(cx);
        // The page counts as opened now, and a rename in another place can have changed its title.
        let opened = library.open(id);
        let content = library.load_database(id);
        let edited = library.edited(id);
        // The open database stays for this view when another view closes before the answer, thus an
        // older content does not take its place.
        let open_database = library.open_database(id);
        let loading = cx.spawn_in(window, async move |this, cx| {
            let loaded = async { Ok((opened.await?.0, content.await?)) }.await;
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
                    let _ = this.update(cx, |_, cx| {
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

    /// Opens a row of the database of the load `load`. In the side peek, it takes the place of the
    /// database.
    fn open_row(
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
