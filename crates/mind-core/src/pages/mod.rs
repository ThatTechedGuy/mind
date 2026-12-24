//! What: This file is responsible for the pages feature. The feature has a page and its id, the
//! questions that the lists ask, the service that the apps call, and the SQL behind it.
//! Why: all the code of the pages is in one folder, thus a change to the pages stays here.
//! How: `service` is the API that the apps call, with the SQL of each short call. `model` holds
//! the types, `rules` holds the rules that need no database, and `storage` holds the SQL of the
//! search, of the blocks, of the links, of the tree, and of the Trash.

pub(crate) mod model;
pub(crate) mod rules;
pub(crate) mod service;
pub(crate) mod storage;

pub use model::{
    DateField, DateRange, Direction, Favourite, FavouritePlace, FoundLine, Page, PageBatch,
    PageCopy, PageCursor, PageId, PageOrder, PagePlace, PageQuery, PageRow, PageStats, PageTree,
    TRASH_DAYS, TrashedPage,
};
pub(crate) use rules::words::search_words;
pub use rules::{
    DateChoice, DropSpot, FavouriteRows, HistoryStep, Recency, TabHistory, TreeRow, Visit,
    date_time, is_just_now, time_ago,
};
pub use service::PagesService;
pub use storage::blocks::KnownBlock;
pub(crate) use storage::styles::linked_pages;
