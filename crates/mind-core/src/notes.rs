//! What: the notes API: what the apps of Mind can do with notes.
//! Why: the views see notes, not tables. Thus the schema can change and the views do not.
//! How: each function sends one job to the store thread and returns a future at once. The
//! future does not borrow the store, thus a view can keep it in a background task.

use crate::{Page, PageId, Result, Store};

/// Returns all the pages, oldest first: the order of the sidebar.
pub fn list(store: &Store) -> impl Future<Output = Result<Vec<Page>>> + use<> {
    store.list_pages()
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
