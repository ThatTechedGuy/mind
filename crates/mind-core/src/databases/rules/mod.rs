//! What: This file is responsible for the rules of the databases that need no database file. The rules
//! are the text of a value, the changes that a command makes, the rows of a view, and Undo.
//! Why: the Mac app, the iPhone app, and the assistants must give the same result. A rule with no SQL
//! and no I/O is easy to test with many random cases.
//! How: `text` changes a value to text and back, for copy, paste, and a change of type. `edit`,
//! `choices`, and `views` give the changes of a command on the fields, the choices, and the views. `paste` gives the changes of a
//! paste into cells. `query` gives the rows of a view in their order and groups, and `filter` tests them. `copy` gives the
//! content of a copy of a database, and `history` keeps the steps for Undo. These rules use only `model`, the page tree, and the order keys of the pages.

mod choices;
mod copy;
mod edit;
mod filter;
mod history;
mod paste;
mod query;
mod text;
mod views;

pub use choices::PickOption;
pub use edit::FieldEdit;
pub(super) use edit::new_title_field;
pub use history::{DatabaseHistory, DatabaseStep};
pub use paste::Paste;
pub use query::RowGroup;
pub(crate) use text::value_words;
pub(super) use views::new_view;
