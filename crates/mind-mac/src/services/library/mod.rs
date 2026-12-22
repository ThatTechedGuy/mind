//! What: This file is responsible for the list of notes that all the windows share, and the list of
//! favourites. It also has the changes to them: rename, a new icon, add to the favourites or remove
//! from them, and move to the Trash.
//! Why: two windows can show the same note. A change in one window must show in the other at
//! once: in each sidebar, each tab, and each open page.
//! How: one GPUI entity for the whole app holds the services and the list. The views read and
//! change the notes only through it, thus no change can skip the events. A view asks it for a
//! change. It tells the pages service, changes the list, and sends a `LibraryEvent`. The sidebars
//! observe the list, and the tabs listen for the events. The database writes on its own
//! thread, thus no window waits for the disk. When a write fails, an alert tells the user, and
//! the list loads again from the database.
//!
//! At the start, the library removes the files that no block uses, such as the picture of a
//! removed block. It also keeps the pictures, which all the views share, and the maker of the
//! web views of the artifacts.
//!
//! The library also keeps the open notes. Each note has one `Note` while a view shows it, thus
//! all the views of a note edit the same text. When the app quits, each note saves its changes.

use std::{
    collections::{HashMap, HashSet},
    time::SystemTime,
};

use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, WeakEntity};
use mind_core::{
    AssetsService, Database, Page, PageBatch, PageCursor, PageId, PageQuery, PageStats,
    PagesService, PeopleService,
};
use mind_editor::Document;

use crate::services::{alert, note::Note, pictures::Pictures, web_views::MakeWebView};

/// The message of the alert when the files that no block uses stay in the database.
const PICTURES_NOT_REMOVED: &str = "Mind could not remove the pictures that no note uses";

/// A change that the views must show.
#[derive(Debug, Clone)]
pub enum LibraryEvent {
    /// The note has this new title.
    Renamed(PageId, String),
    /// The notes went to the Trash, in one step that Undo takes back.
    Trashed(HashSet<PageId>),
    /// The notes came back from the Trash.
    Restored,
}

/// The notes of the app.
pub struct Library {
    /// The pages of the database.
    pages_service: PagesService,
    /// The people of the database.
    people_service: PeopleService,
    /// The notes that are not in the Trash, oldest first: the order of the sidebar. It is
    /// empty until the database answers.
    pages: Vec<Page>,
    /// The ids of the favourite notes, in the order that the user added them. `mind-core`
    /// gives the order; the list keeps it, thus each frame of the sidebar does not sort.
    favourites: Vec<PageId>,
    /// The notes that went to the Trash in the last step, for Undo.
    trashed: Vec<Page>,
    /// The notes that a view shows. A note goes away when its last view closes.
    open_notes: HashMap<PageId, WeakEntity<Note>>,
    /// The pictures of the notes, which all the views share.
    pictures: Entity<Pictures>,
    /// Makes the web views of the artifacts.
    web_views: MakeWebView,
}

impl Library {
    /// Makes the library and starts to load the notes from `db`. The editors make the web views
    /// of the artifacts with `web_views`.
    pub fn new(db: &Database, web_views: MakeWebView, cx: &mut Context<Self>) -> Self {
        let assets = AssetsService::new(db);
        // The database does its jobs in order, thus this removal runs before each edit, and no
        // undo history can need a file that it removes.
        let removed = assets.remove_unused();
        cx.spawn(async move |_, cx| {
            if let Err(error) = removed.await {
                cx.update(|cx| alert::show(PICTURES_NOT_REMOVED, &error, cx));
            }
        })
        .detach();
        let library = Self {
            pages_service: PagesService::new(db),
            people_service: PeopleService::new(db),
            pages: Vec::new(),
            favourites: Vec::new(),
            trashed: Vec::new(),
            open_notes: HashMap::new(),
            pictures: cx.new(|_| Pictures::new(assets)),
            web_views,
        };
        library.reload(cx);
        // The app waits for the saves before it stops.
        cx.on_app_quit(|library, cx| {
            let saves: Vec<_> = library
                .open_notes
                .values()
                .filter_map(WeakEntity::upgrade)
                .filter_map(|note| {
                    note.update(cx, |note, _| note.save())
                        .map(|(saved, _)| saved)
                })
                .collect();
            async move {
                for saved in saves {
                    if let Err(error) = saved.await {
                        eprintln!("mind: the note was not saved: {error}");
                    }
                }
            }
        })
        .detach();
        library
    }

    /// Loads the notes from the database and shows them in place of the list. The database
    /// reads on its own thread, thus the window shows at once, and the rows come when the
    /// notes are ready. A note with a new title also gets it in its tabs.
    fn reload(&self, cx: &mut Context<Self>) {
        let pages = self.pages_service.list();
        cx.spawn(async move |this, cx| match pages.await {
            Ok(pages) => {
                // `update` fails only when the library is gone. Then there is nothing to show.
                let _ = this.update(cx, |library, cx| {
                    library.favourites = Page::favourite_order(&pages);
                    for page in &pages {
                        if library
                            .page(page.id())
                            .is_some_and(|old| old.title() != page.title())
                        {
                            cx.emit(LibraryEvent::Renamed(page.id(), page.title().to_owned()));
                        }
                    }
                    library.pages = pages;
                    cx.notify();
                });
            }
            Err(error) => cx.update(|cx| alert::show("Mind could not load your notes", &error, cx)),
        })
        .detach();
    }

    /// Waits for a write that the list already shows. When it fails, the user sees an alert
    /// with `message`, and the list loads again from the database, thus it shows what is saved.
    fn save(
        &self,
        saved: impl Future<Output = mind_core::Result<()>> + 'static,
        message: &'static str,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show(message, &error, cx));
                let _ = this.update(cx, |library, cx| library.reload(cx));
            }
        })
        .detach();
    }

    /// Returns one batch of the notes that match `query`, for the search window and the
    /// Library screen.
    pub fn find(
        &self,
        query: PageQuery,
        after: Option<PageCursor>,
    ) -> impl Future<Output = mind_core::Result<PageBatch>> + use<> {
        self.pages_service.find(query, after)
    }

    /// Returns the first `count` paragraphs of the note `id`, for a preview.
    pub fn preview(
        &self,
        id: PageId,
        count: usize,
    ) -> impl Future<Output = mind_core::Result<Vec<String>>> + use<> {
        self.pages_service.preview(id, count)
    }

    /// Loads the note `id` with its text, for a tab. The note counts as opened now.
    pub fn open(
        &self,
        id: PageId,
    ) -> impl Future<Output = mind_core::Result<(Page, Document)>> + use<> {
        self.pages_service.open(id)
    }

    /// Returns the open note `id`, for a view. When no view shows the note, it is made from
    /// `document`, which the database gave. Else `document` is older than the open note, and
    /// the open note stays.
    pub fn note(&mut self, id: PageId, document: Document, cx: &mut Context<Self>) -> Entity<Note> {
        if let Some(note) = self.open_notes.get(&id).and_then(WeakEntity::upgrade) {
            return note;
        }
        // Forget the notes that closed.
        self.open_notes.retain(|_, note| note.upgrade().is_some());
        let pages_service = self.pages_service.clone();
        let note = cx.new(|cx| Note::new(id, document, pages_service, cx));
        self.open_notes.insert(id, note.downgrade());
        note
    }

    /// Returns the time of the last change of the note `id`, for the bar of its tab.
    pub fn edited(
        &self,
        id: PageId,
    ) -> impl Future<Output = mind_core::Result<SystemTime>> + use<> {
        self.pages_service.edited(id)
    }

    /// Returns the time of the last change and the counts of words and characters of the note
    /// `id`, for its menu.
    pub fn stats(&self, id: PageId) -> impl Future<Output = mind_core::Result<PageStats>> + use<> {
        self.pages_service.stats(id)
    }

    /// The pictures of the notes, for the views of the notes.
    pub fn pictures(&self) -> &Entity<Pictures> {
        &self.pictures
    }

    /// Makes the web views of the artifacts, for the views of the notes.
    pub fn web_views(&self) -> &MakeWebView {
        &self.web_views
    }

    /// The people service, for the profile.
    pub fn people_service(&self) -> &PeopleService {
        &self.people_service
    }

    /// The notes, oldest first.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The note `id`, when it is in the list.
    pub fn page(&self, id: PageId) -> Option<&Page> {
        self.position(id).map(|index| &self.pages[index])
    }

    /// The index of the note `id` in the list, when it is there.
    pub fn position(&self, id: PageId) -> Option<usize> {
        // The list of notes is in the order of the ids, thus a binary search finds it.
        self.pages.binary_search_by_key(&id, Page::id).ok()
    }

    /// The favourite notes, in the order that the user added them.
    pub fn favourites(&self) -> impl Iterator<Item = &Page> {
        self.favourites.iter().filter_map(|id| self.page(*id))
    }

    /// Makes a new empty note. When the database has made it, the note goes into the list and
    /// `then` gets it, such as to open it or to scroll to its row.
    pub fn create(&mut self, cx: &mut Context<Self>, then: impl FnOnce(Page, &mut App) + 'static) {
        let page = self.pages_service.create();
        Self::add_when_made(page, cx, then);
    }

    /// Makes a copy of the note `id`. When the database has made it, the copy goes into the
    /// list and `then` gets it.
    pub fn duplicate(
        &mut self,
        id: PageId,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        let page = self.pages_service.duplicate(id);
        Self::add_when_made(page, cx, then);
    }

    /// Waits for the database to make `page`, then adds it to the list and gives it to `then`.
    fn add_when_made(
        page: impl Future<Output = mind_core::Result<Page>> + 'static,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        cx.spawn(async move |this, cx| match page.await {
            Ok(page) => {
                let _ = this.update(cx, |library, cx| {
                    // The list is in the order of the ids. A new note has the newest id, thus
                    // it goes at the end, also when two new notes come back in the other order.
                    let index = library.pages.partition_point(|row| row.id() < page.id());
                    library.pages.insert(index, page.clone());
                    cx.notify();
                });
                cx.update(|cx| then(page, cx));
            }
            Err(error) => cx.update(|cx| alert::show("Mind could not make the note", &error, cx)),
        })
        .detach();
    }

    /// Gives the note `id` a new title, and tells all the views. The database does the writes in
    /// the order that they come, thus the last title stays.
    pub fn rename(&mut self, id: PageId, title: &str, cx: &mut Context<Self>) {
        let saved = self.pages_service.rename(id, title);
        self.save(saved, "Mind could not save the title", cx);
        if let Some(index) = self.position(id) {
            self.pages[index].set_title(title);
        }
        cx.emit(LibraryEvent::Renamed(id, title.to_owned()));
        cx.notify();
    }

    /// Adds the note `id` to the end of the favourites, or removes it from them. All the
    /// sidebars show the change at once. The database writes it on its own thread.
    pub fn set_favourite(&mut self, id: PageId, favourite: bool, cx: &mut Context<Self>) {
        let Some(index) = self.position(id) else {
            return;
        };
        if self.pages[index].favourite().is_some() == favourite {
            return;
        }
        let saved = self.pages_service.set_favourite(id, favourite);
        self.save(saved, "Mind could not save the favourite", cx);
        self.pages[index].set_favourite(favourite.then(SystemTime::now));
        self.favourites = Page::favourite_order(&self.pages);
        cx.notify();
    }

    /// Gives the note `id` a new icon, or removes its icon with `None`. Only the sidebar shows
    /// the icon, and it draws from this list.
    pub fn set_icon(&mut self, id: PageId, icon: Option<String>, cx: &mut Context<Self>) {
        let saved = self.pages_service.set_icon(id, icon.as_deref());
        self.save(saved, "Mind could not save the icon", cx);
        if let Some(index) = self.position(id) {
            self.pages[index].set_icon(icon);
        }
        cx.notify();
    }

    /// Moves the notes `ids` to the Trash in one step. When the database has done it, the notes
    /// go out of the list, the views close their tabs, and `restore_trashed` can take the step
    /// back.
    pub fn trash(&mut self, ids: Vec<PageId>, cx: &mut Context<Self>) {
        let trashed = self.pages_service.trash(ids.clone());
        cx.spawn(async move |this, cx| match trashed.await {
            Ok(()) => {
                // A set finds each note in one step, thus all 10,000 notes of a Library with
                // all rows selected leave the list in a fraction of a millisecond.
                let ids: HashSet<PageId> = ids.into_iter().collect();
                let _ = this.update(cx, |library, cx| {
                    let (gone, kept) = std::mem::take(&mut library.pages)
                        .into_iter()
                        .partition(|page| ids.contains(&page.id()));
                    library.pages = kept;
                    library.trashed = gone;
                    library
                        .favourites
                        .retain(|favourite| !ids.contains(favourite));
                    cx.emit(LibraryEvent::Trashed(ids));
                    cx.notify();
                });
            }
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not move the note to the Trash", &error, cx);
            }),
        })
        .detach();
    }

    /// Takes the notes of the last move to the Trash out of it again, for Undo. They come back
    /// into the list with their icon and favourite.
    pub fn restore_trashed(&mut self, cx: &mut Context<Self>) {
        let pages = std::mem::take(&mut self.trashed);
        if pages.is_empty() {
            return;
        }
        let restored = self
            .pages_service
            .restore(pages.iter().map(Page::id).collect());
        cx.spawn(async move |this, cx| match restored.await {
            Ok(()) => {
                let _ = this.update(cx, |library, cx| {
                    library.pages.extend(pages);
                    library.pages.sort_by_key(Page::id);
                    library.favourites = Page::favourite_order(&library.pages);
                    cx.emit(LibraryEvent::Restored);
                    cx.notify();
                });
            }
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not take the note out of the Trash", &error, cx);
            }),
        })
        .detach();
    }
}

// Lets the tabs listen for `LibraryEvent`.
impl EventEmitter<LibraryEvent> for Library {}
