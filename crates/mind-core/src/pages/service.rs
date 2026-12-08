//! What: the pages service: what the apps of Mind can do with pages.
//! Why: the views see pages, not tables. Thus the tables can change and the views do not.
//! How: each method gives one job to the repository, which sends it to the database thread,
//! and returns a future at once. The future does not borrow the service, thus a view can keep
//! it in a background task.

use mind_editor::Document;

use super::repository::PagesRepository;
use crate::{Database, Page, PageBatch, PageCursor, PageId, PageQuery, PageStats, Result};

/// The pages API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct PagesService {
    repository: PagesRepository,
}

impl PagesService {
    /// Makes the service of the pages in `db`.
    pub fn new(db: &Database) -> Self {
        Self {
            repository: PagesRepository { db: db.clone() },
        }
    }

    /// Returns all the pages that are not in the Trash, oldest first: the order of the sidebar.
    pub fn list(&self) -> impl Future<Output = Result<Vec<Page>>> + use<> {
        self.repository.list()
    }

    /// Returns one batch of the pages that match `query`, from the start or from `after`. Give
    /// the `next` cursor of a batch back, with the same query, to get the batch after it.
    pub fn find(
        &self,
        query: PageQuery,
        after: Option<PageCursor>,
    ) -> impl Future<Output = Result<PageBatch>> + use<> {
        self.repository.find(query, after)
    }

    /// Returns the text of the first `count` paragraphs of the page, for a preview. It does not
    /// count as an open.
    pub fn preview(
        &self,
        id: PageId,
        count: usize,
    ) -> impl Future<Output = Result<Vec<String>>> + use<> {
        self.repository.preview(id, count)
    }

    /// Returns the page with this id, with its current title, and its text. The page counts as
    /// opened now, thus it goes to the top of the recent pages.
    pub fn open(&self, id: PageId) -> impl Future<Output = Result<(Page, Document)>> + use<> {
        self.repository.open(id)
    }

    /// Gives the page a new title. An empty title is correct: the apps show "Untitled" for it.
    /// The database does the calls in the order that they come, thus the last title stays.
    pub fn rename(&self, id: PageId, title: &str) -> impl Future<Output = Result<()>> + use<> {
        self.repository.rename(id, title.to_owned())
    }

    /// Gives the page a new icon, such as an emoji. `None` removes the icon: the apps show the
    /// page icon. The database does the calls in the order that they come, thus the last icon
    /// stays.
    pub fn set_icon(
        &self,
        id: PageId,
        icon: Option<&str>,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.repository.set_icon(id, icon.map(str::to_owned))
    }

    /// Returns the time of the last change of the page, and the count of the words and the
    /// characters of its text, as the menu of a note shows them.
    pub fn stats(&self, id: PageId) -> impl Future<Output = Result<PageStats>> + use<> {
        self.repository.stats(id)
    }

    /// Moves the page to the Trash. `list` does not return it after this.
    pub fn trash(&self, id: PageId) -> impl Future<Output = Result<()>> + use<> {
        self.repository.trash(id)
    }

    /// Adds the page to the favourites, or removes it from them. A page that is already a
    /// favourite keeps its first time, thus its place in the list of favourites.
    pub fn set_favourite(
        &self,
        id: PageId,
        favourite: bool,
    ) -> impl Future<Output = Result<()>> + use<> {
        self.repository.set_favourite(id, favourite)
    }

    /// Makes a new empty page with no title, in one transaction, and returns it. Its id is the
    /// newest, thus it comes last in `list`.
    pub fn create(&self) -> impl Future<Output = Result<Page>> + use<> {
        let id = self.repository.add(String::new(), Vec::new());
        async move {
            Ok(Page {
                id: id.await?,
                title: String::new(),
                favourite: None,
                icon: None,
            })
        }
    }

    /// Makes a copy of the page and of all its text, in one transaction, and returns the copy.
    /// The title of the copy is the title followed by " (1)", or empty when the title is empty.
    /// The copy has the newest id, thus it comes last in `list`.
    pub fn duplicate(&self, id: PageId) -> impl Future<Output = Result<Page>> + use<> {
        self.repository.duplicate(id)
    }

    /// Adds a page with this title and one paragraph for each string, in one transaction.
    /// An empty list gives one empty paragraph, because each page has at least one paragraph.
    /// Returns the id of the new page.
    pub fn add(
        &self,
        title: &str,
        paragraphs: Vec<String>,
    ) -> impl Future<Output = Result<PageId>> + use<> {
        self.repository.add(title.to_owned(), paragraphs)
    }
}
