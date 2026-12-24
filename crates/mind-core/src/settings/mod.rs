//! What: This file is responsible for the settings feature. The feature has the settings of the app that
//! an assistant can read and change, such as the theme.
//! Why: the app keeps its settings in a file of its own, and only the app knows the names of its themes.
//! The `mind` command must not know them a second time, and the core must check its access.
//! How: `entity` holds the type. `service` is the API, with the SQL of each call. The app puts its
//! settings with their allowed values in the database, and takes the values that an assistant set.

mod entity;
mod service;

pub use entity::Setting;
pub use service::SettingsService;
