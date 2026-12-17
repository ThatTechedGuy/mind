//! What: This file is responsible for a person who makes pages. It also defines the id of a person.
//! Why: the search can show only the pages that one person made, and the profile of the user
//! has a name that the user can change.
//! How: each page points to the id of its person, thus a new name shows on all the pages at
//! once. Mind has one user for now: the person that the database calls "me".

use uuid::Uuid;

/// The id of a person. It does not change for the life of the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PersonId(pub(crate) Uuid);

/// A person, with the name that the apps show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub(crate) id: PersonId,
    pub(crate) name: String,
}

impl Person {
    /// The id of the person.
    pub fn id(&self) -> PersonId {
        self.id
    }

    /// The name of the person. It is empty until the app or the user gives one.
    pub fn name(&self) -> &str {
        &self.name
    }
}
