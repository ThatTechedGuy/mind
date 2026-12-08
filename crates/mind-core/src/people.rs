//! What: the people API: the profile of the user, and the list of people who made pages.
//! Why: the user sets the name that Mind shows for them, and the search filters the pages by
//! the person who made them.
//! How: as in `notes`, each function sends one job to the store thread and returns a future at
//! once.

use crate::{Person, Result, Store};

/// Returns the person who uses this Mac. Its name is empty until `set_my_name` gives one.
pub fn me(store: &Store) -> impl Future<Output = Result<Person>> + use<> {
    store.load_me()
}

/// Gives the person who uses this Mac a new name. All their pages show it at once.
pub fn set_my_name(store: &Store, name: &str) -> impl Future<Output = Result<()>> + use<> {
    store.rename_me(name.to_owned())
}

/// Returns all the people, in the order of their names.
pub fn list(store: &Store) -> impl Future<Output = Result<Vec<Person>>> + use<> {
    store.list_people()
}
