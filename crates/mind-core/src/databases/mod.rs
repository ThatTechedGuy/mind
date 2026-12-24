//! What: This file is responsible for the databases feature. A database is a page whose pages inside
//! are rows with the same fields. The feature has the fields, the values, and the views of a
//! database, and the service that the apps call.
//! Why: all the code of the databases is in one folder. The rows are pages, thus the Trash, the
//! search, the favourites, and the text of a row need no second copy of the code of `pages`.
//! How: `service` is the API that the apps call. `model` holds the types, `rules` holds the rules
//! that need no database file, such as filter and sort, and `storage` holds the SQL. An app loads the
//! content of a database one time, changes it with `Change`s, and gives the same changes to the
//! service, as it does with the ops of a note. The titles and the order of the rows come from the
//! `PageTree`, thus they have one owner.

#[cfg(test)]
mod fixtures;
mod model;
mod rules;
mod service;
mod storage;

pub use model::{
    Cell, Change, Choice, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Filter, FilterTest,
    Layout, Sort, Value, View, ViewId, ViewSettings,
};
pub(crate) use rules::value_words;
pub use rules::{DatabaseHistory, DatabaseStep, FieldEdit, Paste, PickOption, RowGroup};
pub use service::DatabasesService;
pub(crate) use storage::{copy_fields, from_sql};
