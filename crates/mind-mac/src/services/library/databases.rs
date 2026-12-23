//! What: This file is responsible for the databases in the library. It makes a new database, keeps the
//! open databases, and puts their new rows and new titles in the tree.
//! Why: a database and its rows are pages. The tree has one owner, thus a change to a row must go
//! through the library, and each sidebar and each tab then shows it.
//! How: each database has one `OpenDatabase` while a view shows it, as each note has one `Note`. The
//! open database writes the changes, and tells the library what changed in the tree. The library counts
//! each of these writes, thus an older answer of the database does not take them from the screen.

use gpui_kit::{App, AppContext as _, Context, Entity, WeakEntity};
use mind_core::{DatabaseContent, Page, PageId, PageTree};

use super::{Library, LibraryEvent, Section};
use crate::services::{alert, database::OpenDatabase};

impl Library {
    /// The pages that are not in the Trash, for the titles and the order of the rows of a database.
    pub fn tree(&self) -> &PageTree {
        &self.tree
    }

    /// The number of changes until now to the tree and to the titles of the rows. A view of a database
    /// sorts its rows again only when this is new, and not at each key in the title of a note.
    pub fn row_changes(&self) -> u64 {
        self.row_changes
    }

    /// Makes a new empty database at the end of the pages inside `parent`, or at the end of the top
    /// level for `None`. When it is in the tree, `then` gets its page. The pages above it open in
    /// `section`.
    pub fn create_database(
        &mut self,
        parent: Option<PageId>,
        section: Section,
        cx: &mut Context<Self>,
        then: impl FnOnce(Page, &mut App) + 'static,
    ) {
        self.writes += 1;
        let page = self.databases_service.create(parent);
        let page = async move { Ok(page.await?.into()) };
        self.add_when_made(page, section, cx, then);
    }

    /// Loads the content of the database `id`, for a view.
    pub fn load_database(
        &self,
        id: PageId,
    ) -> impl Future<Output = mind_core::Result<DatabaseContent>> + use<> {
        self.databases_service.load(id)
    }

    /// The database that the page `id` is a row of.
    pub fn database_of(&self, id: PageId) -> Option<PageId> {
        let parent = self.tree.page(self.tree.parent(id)?)?;
        parent.is_database().then(|| parent.id())
    }

    /// Returns the open database of `content`, for a view. When the database is open already,
    /// `content` is older than it, and the open database stays.
    pub fn database(
        &mut self,
        content: DatabaseContent,
        cx: &mut Context<Self>,
    ) -> Entity<OpenDatabase> {
        let id = content.id();
        if let Some(database) = self.open_database(id) {
            return database;
        }
        // Forget the databases that closed.
        self.open_databases
            .retain(|_, database| database.upgrade().is_some());
        let (library, service) = (cx.entity(), self.databases_service.clone());
        let database = cx.new(|_| OpenDatabase::new(content, library, service));
        self.open_databases.insert(id, database.downgrade());
        database
    }

    /// Returns the database `id` when a view shows it.
    pub fn open_database(&self, id: PageId) -> Option<Entity<OpenDatabase>> {
        self.open_databases.get(&id).and_then(WeakEntity::upgrade)
    }

    /// The pages `ids` with all the pages inside them.
    pub(in crate::services) fn with_pages_inside(&self, ids: &[PageId]) -> Vec<PageId> {
        let mut pages = ids.to_vec();
        let mut next = 0;
        while let Some(&id) = pages.get(next) {
            pages.extend(self.tree.children(Some(id)));
            next += 1;
        }
        pages
    }

    /// Puts the row that `added` makes in the tree when the database has made it, and calls `then` before
    /// a view draws. `then` gets `false` when the database made no row.
    pub(in crate::services) fn add_row(
        &mut self,
        added: impl Future<Output = mind_core::Result<Page>> + 'static,
        cx: &mut Context<Self>,
        then: impl FnOnce(bool, &mut App) + 'static,
    ) {
        self.writes += 1;
        self.when_answered(cx, async move |this, cx| match added.await {
            Ok(page) => cx.update(|cx| {
                let _ = this.update(cx, |library, cx| {
                    library.tree.insert(page);
                    library.tree_changed(cx);
                });
                then(true, cx);
            }),
            Err(error) => cx.update(|cx| {
                alert::show("Mind could not add the row", &error, cx);
                then(false, cx);
            }),
        });
    }

    /// Shows the new titles `titles`, which an open database saves, and tells all the views. Returns
    /// the old titles.
    pub(in crate::services) fn set_titles(
        &mut self,
        titles: Vec<(PageId, String)>,
        cx: &mut Context<Self>,
    ) -> Vec<(PageId, String)> {
        if titles.is_empty() {
            return Vec::new();
        }
        self.writes += 1;
        self.row_changes += 1;
        let mut old = Vec::with_capacity(titles.len());
        for (id, title) in titles {
            let Some(page) = self.tree.page_mut(id) else {
                continue;
            };
            let before = page.title().to_owned();
            page.set_title(&title);
            self.update_links_soon(id, before.clone(), &title, cx);
            old.push((id, before));
            cx.emit(LibraryEvent::Renamed(id, title));
        }
        cx.notify();
        old
    }
}
