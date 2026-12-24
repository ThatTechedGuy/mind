//! What: This file is responsible for the state of the Assistants tab of the settings. It has the access
//! of the assistants, and the search for a page to allow.
//! Why: the access is in the database, because the core checks it for each program that writes there.
//! How: a view. It loads the access one time, and shows and saves each change at once. When a save fails,
//! an alert tells the user, and the tab shows the saved access again.

use std::rc::Rc;

use gpui_kit::{
    Context, Entity, Subscription, Task, Window,
    base::input::{InputEvent, InputState},
    div,
    prelude::*,
};
use mind_core::{Access, AssistantsService, PageQuery};

use crate::{
    components::{
        assistants_form::{AssistantsForm, NamedPage},
        shown_title,
    },
    services::{alert, library::Library, mind_command::mind_command},
};

/// The most pages that the search shows.
const FOUND: usize = 5;

/// The Assistants tab.
pub(super) struct AssistantsTab {
    library: Entity<Library>,
    service: AssistantsService,
    /// The access. `None` until the database answers.
    access: Option<Access>,
    search: Entity<InputState>,
    found: Vec<NamedPage>,
    /// Each assistant with the command that adds Mind to it.
    setup: Vec<(&'static str, String)>,
    /// The search on its way. To drop it cancels it.
    _finding: Task<()>,
    _search_edits: Subscription,
}

impl AssistantsTab {
    /// Makes the tab, and loads the access.
    pub(super) fn new(
        library: Entity<Library>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Add a page…"));
        let search_edits = cx.subscribe(&search, |this, _, event, cx| {
            if let InputEvent::Change = event {
                this.find(cx);
            }
        });
        let mind = mind_command();
        let this = Self {
            service: library.read(cx).assistants_service().clone(),
            library,
            access: None,
            search,
            found: Vec::new(),
            setup: vec![
                (
                    "Claude Code",
                    format!("claude mcp add --scope user mind -- {mind} mcp"),
                ),
                ("Amp", format!("amp mcp add mind -- {mind} mcp")),
            ],
            _finding: Task::ready(()),
            _search_edits: search_edits,
        };
        this.load(cx);
        this
    }

    fn load(&self, cx: &mut Context<Self>) {
        let access = self.service.access();
        cx.spawn(async move |this, cx| match access.await {
            Ok(access) => {
                let _ = this.update(cx, |this, cx| {
                    this.access = Some(access);
                    cx.notify();
                });
            }
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not load the access of assistants", &error, cx);
            }),
        })
        .detach();
    }

    /// Shows and saves the access `new`. A new page ends its search.
    fn change(&mut self, new: Access, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.found.clear();
        let saved = self.service.set_access(new.clone());
        self.access = Some(new);
        cx.notify();
        cx.spawn(async move |this, cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| {
                    alert::show("Mind could not save the access of assistants", &error, cx);
                });
                let _ = this.update(cx, |this, cx| this.load(cx));
            }
        })
        .detach();
    }

    /// Finds the pages with the typed text in their title.
    fn find(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.found.clear();
            self._finding = Task::ready(());
            return cx.notify();
        }
        let query = PageQuery {
            text,
            titles_only: true,
            ..PageQuery::default()
        };
        let batch = self.library.read(cx).find(query, None);
        self._finding = cx.spawn(async move |this, cx| {
            let mut rows = Vec::new();
            match batch.await {
                Ok(batch) => batch.append_to(&mut rows),
                Err(error) => eprintln!("mind: the pages did not load: {error}"),
            }
            let _ = this.update(cx, |this, cx| {
                let pages = this
                    .access
                    .as_ref()
                    .and_then(|access| access.pages.as_ref());
                let new = |id| !pages.is_some_and(|pages| pages.contains(&id));
                let rows = rows.iter().map(|row| row.page());
                let named = rows.map(|page| (page.id(), shown_title(page.title()).to_owned()));
                let named = named.filter(|(id, _)| new(*id)).take(FOUND);
                this.found = named.map(|(id, title)| (id, title.into())).collect();
                cx.notify();
            });
        });
    }
}

impl Render for AssistantsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(access) = self.access.clone() else {
            return div().into_any_element();
        };
        let library = self.library.read(cx);
        let allowed = access.pages.iter().flatten();
        let allowed = allowed.map(|id| {
            let title = library.page(*id).map(|page| shown_title(page.title()));
            // The page keeps its access in the Trash, for when it comes back.
            (
                *id,
                title.unwrap_or("A page in the Trash").to_owned().into(),
            )
        });
        let pages = allowed.collect();
        let this = cx.weak_entity();
        AssistantsForm {
            access,
            pages,
            search: self.search.clone(),
            found: self.found.clone(),
            setup: self.setup.clone(),
            on_change: Rc::new(move |access, window, cx| {
                let _ = this.update(cx, |this, cx| this.change(access, window, cx));
            }),
        }
        .into_any_element()
    }
}
