//! What: the people service: the profile of the user, and the list of people who made pages.
//! Why: the user sets the name that Mind shows for them, and the search filters the pages by
//! the person who made them.
//! How: as in the pages service, each method gives one job to the repository and returns a
//! future at once.

use super::repository::PeopleRepository;
use crate::{Database, Person, Result};

/// The people API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct PeopleService {
    repository: PeopleRepository,
}

impl PeopleService {
    /// Makes the service of the people in `db`.
    pub fn new(db: &Database) -> Self {
        Self {
            repository: PeopleRepository { db: db.clone() },
        }
    }

    /// Returns the person who uses this Mac. Its name is empty until `set_my_name` gives one.
    pub fn me(&self) -> impl Future<Output = Result<Person>> + use<> {
        self.repository.me()
    }

    /// Gives the person who uses this Mac a new name. All their pages show it at once.
    pub fn set_my_name(&self, name: &str) -> impl Future<Output = Result<()>> + use<> {
        self.repository.set_my_name(name.to_owned())
    }

    /// Returns all the people, in the order of their names.
    pub fn list(&self) -> impl Future<Output = Result<Vec<Person>>> + use<> {
        self.repository.list()
    }
}
