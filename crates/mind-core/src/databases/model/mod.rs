//! What: This file is responsible for the types of the databases feature. The types are the fields,
//! the values, the views, and the content of a database.
//! Why: the service, the rules, and the SQL use the same types. The types have no SQL and no I/O,
//! thus they are the lowest layer of the feature.
//! How: `field` holds a field, its kind, and its choices. `value` holds the value of a field on a row.
//! `view` holds a view with its filters, sorts, and group. `content` holds all of a database, and the
//! `Change` that changes it. Each id is a UUIDv7, as the id of a page is.

/// Makes the type of an id: a UUID that does not mix with the other ids.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord,
            serde::Serialize, serde::Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub(crate) uuid::Uuid);

        impl $name {
            /// Makes a new id. Two devices do not make the same id.
            pub(crate) fn new() -> Self {
                Self(uuid::Uuid::now_v7())
            }
        }

        // An app that keeps ids in its own types turns them into UUIDs and back.
        impl From<uuid::Uuid> for $name {
            fn from(id: uuid::Uuid) -> Self {
                Self(id)
            }
        }

        impl From<$name> for uuid::Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

mod content;
mod field;
mod value;
mod view;

pub use content::{Change, DatabaseContent};
pub use field::{Choice, ChoiceId, Field, FieldId, FieldKind};
pub use value::{Cell, Value};
pub use view::{Filter, FilterTest, Layout, Sort, View, ViewId, ViewSettings};
