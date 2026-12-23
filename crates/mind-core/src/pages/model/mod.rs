//! What: This file is responsible for the types of the pages feature. The types are a page and
//! its id, and the question that a list asks and its answer.
//! Why: the service, the rules, and the SQL use the same types. The types have no SQL and no
//! I/O, thus they are the lowest layer of the feature.
//! How: `entity` holds a page, its id, and its counts. `query` holds the question of a list,
//! one batch of rows, and the change between a time and the milliseconds that the database
//! keeps. `trash` holds a page in the Trash, and `tree` holds the
//! pages as a tree.

mod entity;
mod query;
mod trash;
mod tree;

pub use entity::{Favourite, FavouritePlace, Page, PageCopy, PageId, PagePlace, PageStats};
pub use query::{
    DateField, DateRange, Direction, FoundLine, PageBatch, PageCursor, PageOrder, PageQuery,
    PageRow,
};
pub(crate) use query::{milliseconds, time};
pub(crate) use trash::TRASH_TIME;
pub use trash::{TRASH_DAYS, TrashedPage};
pub use tree::PageTree;
