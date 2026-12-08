//! What: the notes API: what the apps of Mind can do with notes.
//! Why: the views see notes, not tables. Thus the schema can change and the views do not.
//! How: each function sends one job to the store thread and returns a future at once. The
//! future does not borrow the store, thus a view can keep it in a background task.

use mind_editor::Document;

use crate::{Page, PageBatch, PageCursor, PageId, PageQuery, PageStats, Result, Store};

/// Returns all the pages that are not in the Trash, oldest first: the order of the sidebar.
pub fn list(store: &Store) -> impl Future<Output = Result<Vec<Page>>> + use<> {
    store.list_pages()
}

/// Returns one batch of the pages that match `query`, from the start or from `after`. Give
/// the `next` cursor of a batch back, with the same query, to get the batch after it.
pub fn find(
    store: &Store,
    query: PageQuery,
    after: Option<PageCursor>,
) -> impl Future<Output = Result<PageBatch>> + use<> {
    store.find_pages(query, after)
}

/// Returns the text of the first `count` paragraphs of the page, for a preview. It does not
/// count as an open.
pub fn preview(
    store: &Store,
    id: PageId,
    count: usize,
) -> impl Future<Output = Result<Vec<String>>> + use<> {
    store.preview_page(id, count)
}

/// Returns the page with this id, with its current title, and its text. The page counts as
/// opened now, thus it goes to the top of the recent pages.
pub fn open(store: &Store, id: PageId) -> impl Future<Output = Result<(Page, Document)>> + use<> {
    store.load_page(id)
}

/// Gives the page a new title. An empty title is correct: the apps show "Untitled" for it.
/// The store does the calls in the order that they come, thus the last title stays.
pub fn rename(store: &Store, id: PageId, title: &str) -> impl Future<Output = Result<()>> + use<> {
    store.rename_page(id, title.to_owned())
}

/// Gives the page a new icon, such as an emoji. `None` removes the icon: the apps show the page
/// icon. The store does the calls in the order that they come, thus the last icon stays.
pub fn set_icon(
    store: &Store,
    id: PageId,
    icon: Option<&str>,
) -> impl Future<Output = Result<()>> + use<> {
    store.set_page_icon(id, icon.map(str::to_owned))
}

/// Returns the time of the last change of the page, and the count of the words and the
/// characters of its text, as the menu of a note shows them.
pub fn stats(store: &Store, id: PageId) -> impl Future<Output = Result<PageStats>> + use<> {
    store.page_stats(id)
}

/// Moves the page to the Trash. `list` does not return it after this.
pub fn trash(store: &Store, id: PageId) -> impl Future<Output = Result<()>> + use<> {
    store.trash_page(id)
}

/// Adds the page to the favourites, or removes it from them. A page that is already a favourite
/// keeps its first time, thus its place in the list of favourites.
pub fn set_favourite(
    store: &Store,
    id: PageId,
    favourite: bool,
) -> impl Future<Output = Result<()>> + use<> {
    store.set_favourite(id, favourite)
}

/// Makes a new empty page with no title, in one transaction, and returns it. Its id is the
/// newest, thus it comes last in `list`.
pub fn create(store: &Store) -> impl Future<Output = Result<Page>> + use<> {
    let id = store.add_page(String::new(), Vec::new());
    async move {
        Ok(Page {
            id: id.await?,
            title: String::new(),
            favourite: None,
            icon: None,
        })
    }
}

/// Makes a copy of the page and of all its text, in one transaction, and returns the copy. The
/// title of the copy is the title followed by " (1)", or empty when the title is empty. The
/// copy has the newest id, thus it comes last in `list`.
pub fn duplicate(store: &Store, id: PageId) -> impl Future<Output = Result<Page>> + use<> {
    store.duplicate_page(id)
}

/// Adds a page with this title and one paragraph for each string, in one transaction.
/// An empty list gives one empty paragraph, because each page has at least one paragraph.
/// Returns the id of the new page.
pub fn add(
    store: &Store,
    title: &str,
    paragraphs: Vec<String>,
) -> impl Future<Output = Result<PageId>> + use<> {
    store.add_page(title.to_owned(), paragraphs)
}
