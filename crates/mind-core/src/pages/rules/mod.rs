//! What: This file is responsible for the rules of the pages that need no database. The rules
//! are the calendar groups, the order keys of the blocks, and the text of a time.
//! Why: the Mac app and the iPhone app must give the same result. A rule with no SQL and no I/O
//! is easy to test with many random cases.
//! How: `dates` holds the Date filter and the groups of the lists, `order_keys` the keys that
//! keep the blocks in order, and `time_text` the text of a time, such as "5m ago". These rules
//! use only `model`.

mod dates;
pub(super) mod order_keys;
mod time_text;

pub use dates::{DateChoice, Recency};
pub use time_text::{date_time, is_just_now, time_ago};
