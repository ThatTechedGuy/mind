//! What: This file is responsible for the notes that all the windows share: the tree of the notes
//! and the favourites. It also has the changes to them: a new note, rename, a new icon, add to the
//! favourites or remove from them, and move to the Trash.
//! Why: two windows can show the same note. A change in one window must show in the other at
//! once: in each sidebar, each tab, and each open page.
//! How: one GPUI entity for the whole app holds the services and the tree. The views read and
//! change the notes only through it, thus no change can skip the events. A view asks it for a
//! change. It tells the pages service, changes the tree, and sends a `LibraryEvent`. The sidebars
//! observe the library, and the tabs listen for the events. The database writes on its own
//! thread, thus no window waits for the disk. The library uses the answers in the order of the
//! calls, thus its tree gets the changes in the order that the database did them. When a write
//! fails, an alert tells the user, and the tree loads again from the database. A change that came
//! during that load is not in it. Thus the library counts the writes, and then loads one more time.
//! `tree` keeps the rows that the sidebars show and moves a note in the tree or in the favourites,
//! `undo` takes back the last move or the last move to the Trash, `links` gives the links to a
//! renamed note its new title, and `databases` keeps the open databases and puts their rows in the
//! tree.
//!
//! At the start, the library removes the files that no block uses, such as the picture of a
//! removed block. It also keeps the pictures, which all the views share, and the maker of the
//! web views of the artifacts.
//!
//! The library also keeps the open notes. Each note has one `Note` while a view shows it, thus
//! all the views of a note edit the same text. A `Note` with text that the database does not have
//! also stays after its last view closed. When the app quits, each note saves its changes, and the
//! app waits for all the writes.

mod databases;
mod links;
mod tree;
mod undo;

use std::{
    collections::{HashMap, HashSet},
    mem,
    time::{Duration, SystemTime},
};

use gpui_kit::{App, AppContext as _, AsyncApp, Context, Entity, EventEmitter, Task, WeakEntity};
use mind_core::{
    AssetsService, Database, DatabasesService, FavouriteRows, Page, PageBatch, PageCopy,
    PageCursor, PageId, PageQuery, PageStats, PageTree, PagesService, PeopleService, TreeRow,
};
use mind_editor::{Document, Rename};

pub use tree::Section;
use undo::UndoStep;

use crate::services::{
    alert,
    database::OpenDatabase,
    note::{Note, Saved},
    pictures::Pictures,
    web_views::MakeWebView,
};

/// The message of the alert when the files that no block uses stay in the database.
const PICTURES_NOT_REMOVED: &str = "Mind could not remove the pictures that no note uses";

/// The longest that the app waits for the database before it stops. SQLite also waits this long for a
/// file that another program keeps busy.
// shortcut: after this limit, the last changes are lost and only the error output tells it. Show an alert
// when a program can keep the file busy for so long.
const QUIT_LIMIT: Duration = Duration::from_secs(5);

/// A change that the views must show.
#[derive(Debug, Clone)]
pub enum LibraryEvent {
    /// The note has this new title.
    Renamed(PageId, String),
    /// The notes went to the Trash, in one step that Undo takes back. The notes inside them went
    /// also, and are in the set.
    Trashed(HashSet<PageId>),
    /// The notes came back from the Trash.
    Restored,
    /// A note moved to a new place in the tree, in one step that Undo takes back.
    Moved,
    /// A favourite moved to a new place in the favourites, in one step that Undo takes back.
    FavouriteMoved,
    /// The database has new text of a note, thus the links in it can be new.
    NoteSaved,
}

/// The notes of the app.
pub struct Library {
    /// The pages of the database.
    pages_service: PagesService,
    /// The databases of the user, whose rows are pages.
    databases_service: DatabasesService,
    /// The people of the database.
    people_service: PeopleService,
    /// The notes that are not in the Trash, and the favourites. It is empty until the database
    /// answers.
    tree: PageTree,
    /// The rows of the tree that show now: see `tree_changed`.
    rows: Vec<TreeRow>,
    /// The rows of the favourites that show now: see `tree_changed`.
    favourite_rows: FavouriteRows,
    /// The last step on the tree, for Undo.
    last_step: Option<UndoStep>,
    /// The number of writes that the database got from here: see `write`.
    writes: u64,
    /// The number of changes that a view of a database can show: see `row_changes`.
    row_changes: u64,
    /// The number of restores from the Trash that the database did not answer yet.
    pub(in crate::services) restores: usize,
    /// The work that waits for the last answer of the database: see `when_answered`.
    answers: Task<()>,
    /// The notes that a view shows, and the closed notes with text that is not saved yet.
    open_notes: HashMap<PageId, WeakEntity<Note>>,
    /// The renamed notes whose links wait for the new title, with the title of the links and the new
    /// title: see `links`.
    renamed: HashMap<PageId, (String, String)>,
    /// The renames that the open notes have, and the database not yet, in their order: see
    /// `update_links`.
    renames: Vec<Rename>,
    /// The timer of the change of those links.
    links_timer: Task<()>,
    /// The databases that a view shows.
    open_databases: HashMap<PageId, WeakEntity<OpenDatabase>>,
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
        let mut library = Self {
            pages_service: PagesService::new(db),
            databases_service: DatabasesService::new(db),
            people_service: PeopleService::new(db),
            tree: PageTree::default(),
            rows: Vec::new(),
            favourite_rows: FavouriteRows::default(),
            last_step: None,
            writes: 0,
            row_changes: 0,
            restores: 0,
            answers: Task::ready(()),
            open_notes: HashMap::new(),
            renamed: HashMap::new(),
            renames: Vec::new(),
            links_timer: Task::ready(()),
            open_databases: HashMap::new(),
            pictures: cx.new(|_| Pictures::new(assets)),
            web_views,
        };
        library.reload(cx);
        // Mind can have stopped between a rename and the change of its links.
        library.update_links(cx);
        // Before the app stops, it saves the text that waits, and waits for all the writes on the
        // way: the end of the app ends the database thread. It waits here, because GPUI waits 200 ms
        // at most, and another program can keep the file busy for longer. The strong handle keeps the
        // library after the last window closed, for the notes that the database refused before.
        let this = cx.entity();
        App::on_app_quit(cx, move |cx| {
            let saved = this.update(cx, |library, cx| library.save_notes(cx));
            let executor = cx.foreground_executor();
            if executor.block_with_timeout(QUIT_LIMIT, saved).is_err() {
                eprintln!("mind: the database was busy, thus the last changes were not saved");
            }
            async {}
        })
        .detach();
        library
    }

    /// The pages service, for a write. It counts the write, thus an answer of the database can tell
    /// whether a newer change is on the screen.
    fn write(&mut self) -> &PagesService {
        self.writes += 1;
        &self.pages_service
    }

    /// Saves the text of all the open notes, and waits for all the writes before it also.
    fn save_notes(&mut self, cx: &mut App) -> impl Future<Output = ()> + use<> {
        // shortcut: when the database refuses a title and the app quits before the answer, the links
        // keep the refused title; let this job read the titles first if a user finds such a link.
        self.update_open_links(cx);
        let saves: Vec<_> = self
            .open_notes
            .values()
            .filter_map(WeakEntity::upgrade)
            .filter_map(|note| note.update(cx, |note, _| note.save()))
            .collect();
        // The links get the new title after the saves, which can have the old one.
        let links = self.pages_service.update_links(self.renames.clone());
        async move {
            for (saved, _) in saves {
                if let Err(error) = saved.await {
                    eprintln!("mind: the note was not saved: {error}");
                }
            }
            // The database does its jobs in order, thus all the writes are done after this one.
            if let Err(error) = links.await {
                eprintln!("mind: {}: {error}", links::LINKS_NOT_UPDATED);
            }
        }
    }

    /// Runs `work`, which waits for an answer of the database and changes the tree. The works run in
    /// the order of their calls, as the jobs of the database, thus the tree gets the changes in the
    /// order that the database did them. GPUI alone can run a new work before an older one.
    pub(in crate::services) fn when_answered(
        &mut self,
        cx: &mut Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncApp) + 'static,
    ) {
        let before = mem::replace(&mut self.answers, Task::ready(()));
        self.answers = cx.spawn(async move |this, cx| {
            before.await;
            work(this, cx).await;
        });
    }

    /// Loads the notes from the database and shows them in place of the tree now. The database
    /// thread reads them and builds the tree, thus the window shows at once, and the rows come
    /// when the tree is ready. A note with a new title, such as the old one after a write that failed,
    /// also gets it in its tabs and in its links.
    pub(in crate::services) fn reload(&mut self, cx: &mut Context<Self>) {
        let (tree, writes) = (self.pages_service.tree(), self.writes);
        self.when_answered(cx, async move |this, cx| match tree.await {
            Ok(tree) => {
                // `update` fails only when the library is gone. Then there is nothing to show.
                let _ = this.update(cx, |library, cx| {
                    // This tree does not have the writes after its read, and would take their
                    // changes from the screen.
                    if library.writes != writes {
                        return library.reload(cx);
                    }
                    for page in tree.pages() {
                        let (id, title) = (page.id(), page.title());
                        let old = library.page(id).map(|old| old.title().to_owned());
                        if let Some(old) = old.filter(|old| old != title) {
                            library.update_links_soon(id, old, title, cx);
                            cx.emit(LibraryEvent::Renamed(id, title.to_owned()));
                        }
                    }
                    library.show_tree(tree, cx);
                });
            }
            Err(error) => cx.update(|cx| alert::show("Mind could not load your notes", &error, cx)),
        });
    }

    /// Waits for a write that the views already show. When it fails, the user sees an alert
    /// with `message`, and the tree loads again from the database, thus it shows what is saved.
    fn save(
        &mut self,
        saved: impl Future<Output = mind_core::Result<()>> + 'static,
        message: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.when_answered(cx, async move |this, cx| {
            if let Err(error) = saved.await {
                cx.update(|cx| alert::show(message, &error, cx));
                let _ = this.update(cx, |library, cx| library.reload(cx));
            }
        });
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

    /// Loads the note `id` with its text, for a tab. The note counts as opened now. Its links to a
    /// renamed note already have the new title.
    pub fn open(
        &mut self,
        id: PageId,
        cx: &mut Context<Self>,
    ) -> impl Future<Output = mind_core::Result<(Page, Document)>> + use<> {
        if !self.renamed.is_empty() {
            self.update_links(cx);
        }
        self.pages_service.open(id)
    }

    /// Returns the open note `id`, for a view. When the note is not open, it is made from
    /// `document`, which the database gave. Else `document` is older than the open note, and
    /// the open note stays.
    pub fn note(&mut self, id: PageId, document: Document, cx: &mut Context<Self>) -> Entity<Note> {
        if let Some(note) = self.open_note(id) {
            return note;
        }
        // Forget the notes that closed.
        self.open_notes.retain(|_, note| note.upgrade().is_some());
        let pages_service = self.pages_service.clone();
        let note = cx.new(|cx| {
            let mut note = Note::new(id, document, pages_service);
            // The database can still have an old title, after a job that failed.
            for rename in &self.renames {
                note.rename_links(rename.clone(), cx);
            }
            note
        });
        cx.subscribe(&note, |_, _, _: &Saved, cx| {
            cx.emit(LibraryEvent::NoteSaved)
        })
        .detach();
        self.open_notes.insert(id, note.downgrade());
        note
    }

    /// Returns the note `id` when a view shows it, or when it has text that is not saved yet.
    pub fn open_note(&self, id: PageId) -> Option<Entity<Note>> {
        self.open_notes.get(&id).and_then(WeakEntity::upgrade)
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

    /// The note `id`, when it is not in the Trash.
    pub fn page(&self, id: PageId) -> Option<&Page> {
        self.tree.page(id)
    }

    /// The favourite notes, in the order that the user gave them.
    pub fn favourites(&self) -> impl Iterator<Item = &Page> {
        self.tree
            .favourites()
            .iter()
            .filter_map(|id| self.page(*id))
    }

    /// Makes a new empty note at the end of the notes inside `parent`, or at the end of the top
    /// level for `None`. When the database has made it, the note goes into the tree and `then`
    /// gets it, such as to open it or to scroll to its row. The pages above it open in `section`.
    pub fn create(
        &mut self,
        parent: Option<PageId>,
        section: Section,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        let page = self.write().create(parent);
        let page = async move { Ok(page.await?.into()) };
        self.add_when_made(page, section, cx, then);
    }

    /// Makes a copy of the note `id` next to it, without the notes inside it. A copy of a database
    /// has copies of its rows. When the database file has the copy, it goes into the tree and `then`
    /// gets it. The pages above it open in `section`.
    pub fn duplicate(
        &mut self,
        id: PageId,
        section: Section,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        let page = self.write().duplicate(id);
        self.add_when_made(page, section, cx, then);
    }

    /// Waits for the database to make a page, then adds it to the tree, opens the pages above it in
    /// `section`, and gives it to `then`. A copy of a row also gets its values in the open database.
    fn add_when_made(
        &mut self,
        made: impl Future<Output = mind_core::Result<PageCopy>> + 'static,
        section: Section,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        let writes = self.writes;
        self.when_answered(cx, async move |this, cx| match made.await {
            Ok(PageCopy {
                page,
                rows,
                moved,
                values,
            }) => {
                let _ = this.update(cx, |library, cx| {
                    // The user can have moved one of these pages since. Only the database knows
                    // its place then.
                    if library.writes == writes {
                        library.tree.set_places(moved);
                    } else if !moved.is_empty() {
                        library.reload(cx);
                    }
                    library.tree.insert(page.clone());
                    if !rows.is_empty() {
                        library.tree.restore(rows);
                    }
                    let database = library.database_of(page.id());
                    if let Some(database) = database.and_then(|id| library.open_database(id)) {
                        database.update(cx, |database, cx| database.show_saved(values, cx));
                    }
                    library.reveal(page.id(), section, cx);
                });
                cx.update(|cx| then(page, cx));
            }
            Err(error) => cx.update(|cx| alert::show("Mind could not make the note", &error, cx)),
        });
    }

    /// Gives the note `id` a new title, and tells all the views. The database does the writes in
    /// the order that they come, thus the last title stays.
    pub fn rename(&mut self, id: PageId, title: &str, cx: &mut Context<Self>) {
        let saved = self.write().rename(id, title);
        self.save(saved, "Mind could not save the title", cx);
        if let Some(page) = self.tree.page_mut(id) {
            let old = page.title().to_owned();
            page.set_title(title);
            self.update_links_soon(id, old, title, cx);
        }
        // shortcut: each key in the title of a row sorts the rows of an open view again. The whole key
        // then takes 12 ms with 10,000 rows by title. Wait for a pause in the typing when a database is
        // larger.
        self.row_changes += u64::from(self.database_of(id).is_some());
        cx.emit(LibraryEvent::Renamed(id, title.to_owned()));
        cx.notify();
    }

    /// Adds the notes `ids` to the end of the favourites in one step, or removes them. The
    /// database gives each new favourite its place, thus the sidebars show the change when it
    /// answers.
    pub fn set_favourites(&mut self, ids: Vec<PageId>, favourite: bool, cx: &mut Context<Self>) {
        let changed = self.write().set_favourites(ids, favourite);
        self.when_answered(cx, async move |this, cx| match changed.await {
            Ok(changed) => {
                let _ = this.update(cx, |library, cx| {
                    library.tree.set_favourites(changed);
                    library.tree_changed(cx);
                });
            }
            Err(error) => {
                cx.update(|cx| alert::show("Mind could not save the favourite", &error, cx));
            }
        });
    }

    /// Gives the note `id` a new icon, or removes its icon with `None`. Only the sidebar shows
    /// the icon, and it draws from this tree.
    pub fn set_icon(&mut self, id: PageId, icon: Option<String>, cx: &mut Context<Self>) {
        let saved = self.write().set_icon(id, icon.as_deref());
        self.save(saved, "Mind could not save the icon", cx);
        if let Some(page) = self.tree.page_mut(id) {
            page.set_icon(icon);
        }
        cx.notify();
    }

    /// Moves the notes `ids`, with all the notes inside them, to the Trash in one step. When the
    /// database has done it, the notes go out of the tree, the views close their tabs, and `undo`
    /// can take the step back.
    pub fn trash(&mut self, ids: Vec<PageId>, cx: &mut Context<Self>) {
        let trashed = self.write().trash(ids.clone());
        self.when_answered(cx, async move |this, cx| match trashed.await {
            // The notes were already in the Trash, such as after a second click before the first
            // answer. Undo must still take back the step that moved them.
            Ok(gone) if gone.is_empty() => {}
            Ok(gone) => {
                // A set finds each note in one step, because a branch can have all the notes.
                let ids: HashSet<PageId> = gone.iter().copied().collect();
                let _ = this.update(cx, |library, cx| {
                    library.tree.remove(&ids);
                    library.last_step = Some(UndoStep::Trash(gone));
                    cx.emit(LibraryEvent::Trashed(ids));
                    library.tree_changed(cx);
                });
            }
            Err(error) => {
                cx.update(|cx| {
                    alert::show("Mind could not move the note to the Trash", &error, cx);
                });
                let _ = this.update(cx, |library, cx| drop(library.forget_restore(&ids, cx)));
            }
        });
    }
}

// Lets the tabs listen for `LibraryEvent`.
impl EventEmitter<LibraryEvent> for Library {}
