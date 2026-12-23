//! What: This file is responsible for the backlinks of an open note or database. It keeps the
//! notes that link to it, and whether their list is open.
//! Why: another note, another window, or an undo can add or remove a link at any time, and the list
//! must then change. But the notes of the hidden tabs must not ask the database at each save.
//! How: a view that listens to the library. After a save, a rename, or a move to the Trash, its list
//! is old, and the next draw asks the database again. A view that is not on the screen does not
//! draw, thus it asks nothing. With no backlinks, it draws nothing. A click on a note goes out as an
//! `OpenPage` event.

use std::rc::Rc;

use gpui_kit::{App, Context, Entity, EventEmitter, Subscription, Task, Window, div, prelude::*};
use mind_core::{Page, PageId};

use crate::{
    components,
    services::{
        alert,
        library::{Library, LibraryEvent},
    },
};

/// The event of a click on a link to a page, or on a backlink: the page to open.
#[derive(Debug, Clone)]
pub struct OpenPage(pub Page);

/// The backlinks of one note.
pub struct Backlinks {
    /// The notes of the app.
    library: Entity<Library>,
    /// The note.
    page: PageId,
    /// The notes that link to it, the last changed first.
    pages: Rc<[Page]>,
    /// Whether the list is open. As in Notion, it is closed at first.
    open: bool,
    /// The load of the list, or `None` when the list is old and the next draw must load it.
    loading: Option<Task<()>>,
    /// The listeners for the changes that can change the list.
    _library: [Subscription; 2],
}

impl Backlinks {
    /// Makes the backlinks of the note `page`.
    pub fn new(library: Entity<Library>, page: PageId, cx: &mut Context<Self>) -> Self {
        // The library notifies for a new title, a new icon, and a move to or from the Trash.
        let changes = cx.observe(&library, |this, _, cx| this.forget(cx));
        let saves = cx.subscribe(&library, |this, _, event, cx| {
            if let LibraryEvent::NoteSaved = event {
                this.forget(cx);
            }
        });
        Self {
            library,
            page,
            pages: Rc::from([]),
            open: false,
            loading: None,
            _library: [changes, saves],
        }
    }

    /// Marks the list as old. The list on the screen stays until the new one comes.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.loading = None;
        cx.notify();
    }

    /// Asks the database for the list.
    fn load(&mut self, cx: &mut Context<Self>) {
        let pages = self.library.read(cx).backlinks(self.page);
        self.loading = Some(cx.spawn(async move |this, cx| {
            let pages = pages.await;
            let _ = this.update(cx, |this, cx| match pages {
                Ok(pages) if *this.pages != *pages => {
                    this.pages = pages.into();
                    cx.notify();
                }
                Ok(_) => {}
                Err(error) => alert::show("Mind could not load the backlinks", &error, cx),
            });
        }));
    }
}

// Lets the editor send the click on.
impl EventEmitter<OpenPage> for Backlinks {}

impl Render for Backlinks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.loading.is_none() {
            self.load(cx);
        }
        let (toggle, open) = (cx.weak_entity(), cx.weak_entity());
        let list = (!self.pages.is_empty()).then(|| components::backlinks::Backlinks {
            pages: self.pages.clone(),
            open: self.open,
            on_toggle: Rc::new(move |_, cx: &mut App| {
                let _ = toggle.update(cx, |this, cx| {
                    this.open = !this.open;
                    cx.notify();
                });
            }),
            on_open: Rc::new(move |page, _, cx: &mut App| {
                let _ = open.update(cx, |_, cx| cx.emit(OpenPage(page)));
            }),
        });
        div().children(list)
    }
}
