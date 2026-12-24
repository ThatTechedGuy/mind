//! What: This file is responsible for the assistants, such as Claude Code. The feature has the access
//! that the user gives them, and the guard of each of their changes.
//! Why: an assistant must not write where the user does not let it, whatever program it uses. Thus the
//! core checks the access, and not the `mind` command.
//! How: `entity` holds the types, and `service` is the API of the settings. `guard` runs each change of
//! an assistant: `Database::write` calls it.

mod entity;
mod guard;
mod service;

pub use entity::{Access, AccessMode, RequestId};
pub(crate) use guard::guard;
pub use service::AssistantsService;
