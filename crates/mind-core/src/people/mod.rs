//! What: This file is responsible for the people feature. The feature has a person and its id, the
//! service that the apps call, and the SQL behind it.
//! Why: all the code of the people is in one folder, thus a change to the people stays here.
//! How: `entity` holds the types. `service` is the API, with the SQL of each call.

mod entity;
mod service;

pub use entity::{Person, PersonId};
pub use service::PeopleService;
