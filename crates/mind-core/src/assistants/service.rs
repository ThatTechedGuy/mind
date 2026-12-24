//! What: This file is responsible for the assistants service. The service reads and writes the access
//! that the user gives to assistants.
//! Why: Settings → Assistants shows the access and changes it, and an assistant can read it to know what
//! it can do. An assistant must not give itself more access.
//! How: as in the pages service, each method sends one job to the database thread and returns a future at
//! once. A handle of an assistant cannot write the access.

use rusqlite::Connection;

use super::{Access, ChangeId, guard::access, undo::undo};
use crate::{Database, Result};

/// The assistants API. A clone is cheap and uses the same database thread.
#[derive(Debug, Clone)]
pub struct AssistantsService {
    pub(super) db: Database,
}

impl AssistantsService {
    /// Makes the service of the assistants of `db`.
    pub fn new(db: &Database) -> Self {
        Self { db: db.clone() }
    }

    /// Returns the access that the user gives to assistants.
    pub fn access(&self) -> impl Future<Output = Result<Access>> + use<> {
        self.db.call(|db: &mut Connection| Ok(access(db)?))
    }

    /// Gives assistants the access `new`. Only the user can do this.
    pub fn set_access(&self, new: Access) -> impl Future<Output = Result<()>> + use<> {
        self.db.write_as_user(move |db: &Connection| {
            db.prepare_cached("UPDATE assistant_access SET mode = ?1, everywhere = ?2")?
                .execute((new.mode.code(), new.pages.is_none()))?;
            db.prepare_cached("DELETE FROM assistant_page")?
                .execute([])?;
            // A page can be deleted for ever while the settings show it.
            let mut add = db.prepare_cached(
                "INSERT INTO assistant_page (page_id) SELECT id FROM page WHERE id = ?1",
            )?;
            for page in new.pages.into_iter().flatten() {
                add.execute([page.0])?;
            }
            Ok(())
        })
    }

    /// Takes the change `id` of an assistant back, in one transaction. What the user changed since at other places
    /// stays.
    /// When the user changed the same blocks of a page since, or its structure, it fails with
    /// `Error::PageChanged` and takes nothing back.
    /// A page that the assistant made goes to the Trash. A change that was taken back does nothing. After
    /// it, the app calls `PagesService::update_links`, as after a rename.
    pub fn undo(&self, id: ChangeId) -> impl Future<Output = Result<()>> + use<> {
        let author = self.db.author();
        self.db
            .write(move |db: &Connection| undo(db, id, author.as_deref()))
    }
}
