//! What: the people feature: a person and its id, the service that the apps call, and the SQL
//! behind it.
//! Why: all the code of the people is in one folder, thus a change to the people stays here.
//! How: `entity` holds the types. `service` is the API. `repository` holds the SQL, and only
//! the service calls it.

mod entity;
mod repository;
mod service;

pub use entity::{Person, PersonId};
pub use service::PeopleService;
