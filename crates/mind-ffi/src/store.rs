//! What: This file is responsible for the notes database of the iPhone app. It has the calls on
//! one note, on the pictures, and on the name of the user.
//! Why: Swift gets one object for the database, and each call of it runs on the thread of the
//! database, thus no call holds the screen.
//! How: `Store` holds the services of `mind-core`, and the tree that `library` reads. A call that
//! changes the tree loads the tree again before it returns, thus the sidebar always shows what the
//! database has.

use std::{sync::Mutex, time::SystemTime};

use boltffi::*;
use mind_core::{AssetsService, PageId, PagesService, PeopleService, time_ago};
use mind_editor::AssetId;
use uuid::Uuid;

use crate::{
    Editor, MindError, Note, NoteStats, Picture, Search, SearchQuery,
    library::{Library, Step, page_ids},
    lock,
};

/// The notes database of the app.
#[export]
pub struct Store {
    pub(crate) pages: PagesService,
    pub(crate) library: Mutex<Library>,
    people: PeopleService,
    assets: AssetsService,
}

#[export]
impl Store {
    /// Opens the database at `path`, and makes the file and its folder if they are not there.
    /// It waits for the file, thus call it one time, before the first view.
    pub fn open(path: &str) -> Result<Self, MindError> {
        let db = mind_core::Database::open(path)?;
        let assets = AssetsService::new(&db);
        // The database has the job when the call returns. No editor is open yet, thus no undo
        // needs a picture that no block uses. A failure leaves the files for the next start.
        drop(assets.remove_unused());
        Ok(Self {
            pages: PagesService::new(&db),
            library: Mutex::default(),
            people: PeopleService::new(&db),
            assets,
        })
    }

    /// The editor of the note `id`. The note counts as opened now.
    pub async fn open_note(&self, id: Uuid) -> Result<Editor, MindError> {
        let (page, document) = self.pages.open(id.into()).await?;
        Ok(Editor::new(&page, document, self.pages.clone()))
    }

    /// The facts of the note `id` that its menu shows.
    pub async fn stats(&self, id: Uuid) -> Result<NoteStats, MindError> {
        let stats = self.pages.stats(id.into()).await?;
        Ok(NoteStats {
            edited: time_ago(stats.edited(), SystemTime::now()),
            words: stats.words() as u64,
            characters: stats.characters() as u64,
        })
    }

    /// Makes a new empty note at the end of the notes inside `parent`, or at the end of the top
    /// level for `nil`.
    pub async fn create(&self, parent: Option<Uuid>) -> Result<Note, MindError> {
        let page = self.pages.create(parent.map(PageId::from)).await?;
        self.tree_changed().await?;
        Ok((&page).into())
    }

    /// Makes a copy of the note `id` and its text.
    pub async fn duplicate(&self, id: Uuid) -> Result<Note, MindError> {
        let (copy, _) = self.pages.duplicate(id.into()).await?;
        self.tree_changed().await?;
        Ok((&copy).into())
    }

    /// Gives the note `id` a new title. An open note takes its title through its editor.
    pub async fn rename(&self, id: Uuid, title: String) -> Result<(), MindError> {
        self.pages.rename(id.into(), &title).await?;
        self.load_library().await
    }

    /// Gives the note `id` a new icon, or removes it with `nil`.
    pub async fn set_icon(&self, id: Uuid, icon: Option<String>) -> Result<(), MindError> {
        self.pages.set_icon(id.into(), icon.as_deref()).await?;
        self.load_library().await
    }

    /// Adds the notes `ids` to the favourites, or removes them.
    pub async fn set_favourites(&self, ids: Vec<Uuid>, favourite: bool) -> Result<(), MindError> {
        self.pages.set_favourites(page_ids(ids), favourite).await?;
        self.tree_changed().await
    }

    /// Starts a search. Call `next_batch` on it for the rows, 50 at a time.
    pub fn search(&self, query: SearchQuery) -> Search {
        Search::new(self.pages.clone(), query)
    }

    /// Saves the picture in `bytes`. It refuses a file that is too large or not a picture.
    pub async fn add_picture(&self, bytes: Vec<u8>) -> Result<Picture, MindError> {
        let asset = self.assets.add(bytes).await?;
        Ok(Picture {
            asset: asset.id.uuid(),
            width: asset.size.0,
            height: asset.size.1,
        })
    }

    /// The bytes of the picture `asset`.
    pub async fn picture(&self, asset: Uuid) -> Result<Vec<u8>, MindError> {
        Ok(self.assets.bytes(AssetId::from_uuid(asset)).await?.1)
    }

    /// The name of the user. Empty until the user gives one.
    pub async fn my_name(&self) -> Result<String, MindError> {
        Ok(self.people.me().await?.name().to_owned())
    }

    /// Gives the user a new name.
    pub async fn set_my_name(&self, name: String) -> Result<(), MindError> {
        Ok(self.people.set_my_name(&name).await?)
    }
}

impl Store {
    /// Loads the tree after a change that is not a step of the Undo bar. The change can have
    /// given the notes around it new places, thus the last move cannot go back exactly. Undo of the
    /// Trash stays, because it does not depend on the other notes.
    async fn tree_changed(&self) -> Result<(), MindError> {
        lock(&self.library)
            .step
            .take_if(|step| !matches!(step, Step::Trash(_)));
        self.load_library().await
    }
}
