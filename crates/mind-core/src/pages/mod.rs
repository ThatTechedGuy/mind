//! What: the pages feature: a page and its id, the questions that the lists ask, the service
//! that the apps call, and the SQL behind it.
//! Why: all the code of the pages is in one folder, thus a change to the pages stays here.
//! How: `entity` and `query` hold the types. `service` is the API. `repository` and `search`
//! hold the SQL, and only the service calls them.

mod entity;
mod query;
mod repository;
mod search;
mod service;

pub use entity::{Page, PageId, PageStats};
pub use query::{
    DateField, DateRange, Direction, PageBatch, PageCursor, PageOrder, PageQuery, PageRow,
};
pub use service::PagesService;
