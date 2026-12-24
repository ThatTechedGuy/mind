//! What: This file is responsible for the history of the pages. The feature has a version of a page
//! and its id, the service that the apps call, and the SQL behind it.
//! Why: the user can see and restore an old text, also after an assistant changed the page.
//! How: `entity` holds the types, and `service` is the API. `storage` makes the versions: the calls
//! that change a title or a text call it first, in their own transaction. `thinning` has the rule
//! that tells which old versions go.

mod entity;
mod service;
mod storage;
mod thinning;

pub use entity::{PageVersion, VersionId};
pub use service::HistoryService;
pub use storage::OTHER_DEVICE;
pub(crate) use storage::{before_change, keep_both, made};
