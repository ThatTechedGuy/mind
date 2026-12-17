//! What: This file is responsible for the pages feature. The feature has a page and its id, the
//! questions that the lists ask, the service that the apps call, and the SQL behind it.
//! Why: all the code of the pages is in one folder, thus a change to the pages stays here.
//! How: `service` is the API that the apps call, with the SQL of each short call. `model` holds
//! the types, `rules` holds the rules that need no database, and `storage` holds the SQL of the
//! search and of the blocks.

mod model;
mod rules;
mod service;
mod storage;

pub use model::{
    DateField, DateRange, Direction, Page, PageBatch, PageCursor, PageId, PageOrder, PageQuery,
    PageRow, PageStats,
};
pub use rules::{DateChoice, Recency, date_time, is_just_now, time_ago};
pub use service::PagesService;
