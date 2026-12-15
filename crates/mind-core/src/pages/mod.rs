//! What: the pages feature: a page and its id, the questions that the lists ask, the service
//! that the apps call, and the SQL behind it.
//! Why: all the code of the pages is in one folder, thus a change to the pages stays here.
//! How: `entity` and `query` hold the types. `service` is the API, with the SQL of each call.
//! `search` holds the SQL and the matching of `PagesService::find`, `blocks` the load and the
//! save of the blocks, and `styles` the bytes of the styles of a block.

mod blocks;
mod dates;
mod entity;
mod order_keys;
mod query;
mod search;
mod service;
mod styles;

pub use dates::{DateChoice, Recency};
pub use entity::{Page, PageId, PageStats};
pub use query::{
    DateField, DateRange, Direction, PageBatch, PageCursor, PageOrder, PageQuery, PageRow,
};
pub use service::PagesService;
