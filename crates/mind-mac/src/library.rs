//! What: the list of notes that all the windows share, the list of favourites, and the changes
//! to them: rename, a new icon, add to the favourites or remove from them, and move to the Trash.
//! Why: two windows can show the same note. A change in one window must show in the other at
//! once: in each sidebar, each tab, and each open page.
//! How: one GPUI entity for the whole app holds the store and the list. A view asks it for a
//! change. It tells the store, changes the list, and sends a `LibraryEvent`. The sidebars
//! observe the list, and the page views listen for the events. The store writes on its own
//! thread, thus no window waits for the disk.

use std::time::SystemTime;

use gpui_kit::{App, AppContext as _, Context, EventEmitter};
use mind_core::{Page, PageId, Store, notes};

/// A change that the views must show.
#[derive(Debug, Clone)]
pub enum LibraryEvent {
    /// The note has this new title.
    Renamed(PageId, String),
    /// The note went to the Trash.
    Trashed(PageId),
}

/// The notes of the app.
pub struct Library {
    /// The store, which owns the database.
    store: Store,
    /// The notes that are not in the Trash, oldest first: the order of the sidebar. It is
    /// empty until the store answers.
    pages: Vec<Page>,
    /// The ids of the favourite notes, in the order that the user added them.
    favourites: Vec<PageId>,
}

impl Library {
    /// Makes the library and starts to load the notes from `store`.
    pub fn new(store: Store, cx: &mut Context<Self>) -> Self {
        // The store reads on its own thread. This task only waits for the answer, thus the
        // window shows at once, and the rows come when the notes are ready.
        let pages = notes::list(&store);
        cx.spawn(async move |this, cx| match pages.await {
            Ok(pages) => {
                // `update` fails only when the library is gone. Then there is nothing to show.
                let _ = this.update(cx, |library, cx| {
                    let mut favourites: Vec<_> = pages
                        .iter()
                        .filter_map(|page| Some((page.favourite()?, page.id())))
                        .collect();
                    favourites.sort();
                    library.favourites = favourites.into_iter().map(|(_, id)| id).collect();
                    library.pages = pages;
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the notes did not load: {error}"),
        })
        // `detach` lets the task run to its end without a handle to keep it.
        .detach();
        Self {
            store,
            pages: Vec::new(),
            favourites: Vec::new(),
        }
    }

    /// The store, for the calls that change no other view, such as to load a note.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The notes, oldest first.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The favourite notes, in the order that the user added them.
    pub fn favourites(&self) -> impl Iterator<Item = &Page> {
        // The list of notes is in the order of the ids, thus a binary search finds each one.
        self.favourites.iter().filter_map(|id| {
            let index = self.pages.binary_search_by_key(id, Page::id).ok()?;
            Some(&self.pages[index])
        })
    }

    /// Adds a note that the store made, and returns its index in the list.
    pub fn add(&mut self, page: Page, cx: &mut Context<Self>) -> usize {
        // The list is in the order of the ids. A new note has the newest id, thus it goes at
        // the end, also when two new notes come back in the other order.
        let index = self.pages.partition_point(|row| row.id() < page.id());
        self.pages.insert(index, page);
        cx.notify();
        index
    }

    /// Makes a new empty note. When the store has made it, the note goes into the list and
    /// `then` gets it, such as to open it or to scroll to its row.
    pub fn create(&mut self, cx: &mut Context<Self>, then: impl FnOnce(Page, &mut App) + 'static) {
        let page = notes::create(&self.store);
        cx.spawn(async move |this, cx| match page.await {
            Ok(page) => {
                let _ = this.update(cx, |library, cx| library.add(page.clone(), cx));
                cx.update(|cx| then(page, cx));
            }
            Err(error) => eprintln!("mind: the note was not made: {error}"),
        })
        .detach();
    }

    /// Gives the note `id` a new title, and tells all the views. The store does the writes in
    /// the order that they come, thus the last title stays.
    pub fn rename(&mut self, id: PageId, title: &str, cx: &mut Context<Self>) {
        let saved = notes::rename(&self.store, id, title);
        cx.background_spawn(async move {
            if let Err(error) = saved.await {
                eprintln!("mind: the title was not saved: {error}");
            }
        })
        .detach();
        if let Some(page) = self.pages.iter_mut().find(|page| page.id() == id) {
            page.set_title(title);
        }
        cx.emit(LibraryEvent::Renamed(id, title.to_owned()));
        cx.notify();
    }

    /// Adds the note `id` to the end of the favourites, or removes it from them. All the
    /// sidebars show the change at once. The store writes it on its own thread.
    pub fn set_favourite(&mut self, id: PageId, favourite: bool, cx: &mut Context<Self>) {
        let Some(page) = self.pages.iter_mut().find(|page| page.id() == id) else {
            return;
        };
        if page.favourite().is_some() == favourite {
            return;
        }
        let saved = notes::set_favourite(&self.store, id, favourite);
        cx.background_spawn(async move {
            if let Err(error) = saved.await {
                eprintln!("mind: the favourite was not saved: {error}");
            }
        })
        .detach();
        page.set_favourite(favourite.then(SystemTime::now));
        if favourite {
            self.favourites.push(id);
        } else {
            self.favourites.retain(|favourite| *favourite != id);
        }
        cx.notify();
    }

    /// Gives the note `id` a new icon, or removes its icon with `None`. Only the sidebar shows
    /// the icon, and it draws from this list.
    pub fn set_icon(&mut self, id: PageId, icon: Option<String>, cx: &mut Context<Self>) {
        let saved = notes::set_icon(&self.store, id, icon.as_deref());
        cx.background_spawn(async move {
            if let Err(error) = saved.await {
                eprintln!("mind: the icon was not saved: {error}");
            }
        })
        .detach();
        if let Some(page) = self.pages.iter_mut().find(|page| page.id() == id) {
            page.set_icon(icon);
        }
        cx.notify();
    }

    /// Moves the note `id` to the Trash. When the store has done it, the note goes out of the
    /// list, and the views close its tabs.
    pub fn trash(&mut self, id: PageId, cx: &mut Context<Self>) {
        let trashed = notes::trash(&self.store, id);
        cx.spawn(async move |this, cx| match trashed.await {
            Ok(()) => {
                let _ = this.update(cx, |library, cx| {
                    library.pages.retain(|page| page.id() != id);
                    library.favourites.retain(|favourite| *favourite != id);
                    cx.emit(LibraryEvent::Trashed(id));
                    cx.notify();
                });
            }
            Err(error) => eprintln!("mind: the note did not go to the Trash: {error}"),
        })
        .detach();
    }
}

// Lets the page views listen for `LibraryEvent`.
impl EventEmitter<LibraryEvent> for Library {}
