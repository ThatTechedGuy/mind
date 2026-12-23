//! What: This file is responsible for the rules of the pages that need no database. The rules
//! are the calendar groups, the order keys, the text of a time, and the rows and
//! the drops of the page tree and of the favourites.
//! Why: the Mac app and the iPhone app must give the same result. A rule with no SQL and no I/O
//! is easy to test with many random cases.
//! How: `dates` holds the Date filter and the groups of the lists, `order_keys` the keys that
//! keep the blocks and the pages in order, `time_text` the text of a time, such as "5m ago",
//! `tree` the rows of the page tree and the drops on them, and `favourites` the same for the
//! favourites. These rules use only `model`.

mod dates;
mod favourites;
pub(super) mod order_keys;
mod time_text;
mod tree;

pub use dates::{DateChoice, Recency};
pub use favourites::FavouriteRows;
pub use time_text::{date_time, is_just_now, time_ago};
pub use tree::{DropSpot, TreeRow};
