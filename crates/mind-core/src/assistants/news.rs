//! What: This file is responsible for the news of the assistants. It gives an open app the last changes
//! of the assistants, and the marks on the changed blocks.
//! Why: the user must see at once which assistant changed what, and must be able to undo it. The blocks
//! that changed stay marked until the user looks at them.
//! How: the ids of the changes are in the order of time, thus an app asks for the changes after the last
//! one that it knows. A mark goes when the app tells that the user saw it, and also with its block.

use std::collections::HashMap;

use mind_editor::BlockId;
use rusqlite::Connection;
use uuid::Uuid;

use super::{AssistantChange, AssistantsService, ChangeId};
use crate::{Error, PageId, Result, pages::model::time};

impl AssistantsService {
    /// Returns the last change of an assistant, for the first call of `changes_after`.
    pub fn last_change(&self) -> impl Future<Output = Result<Option<ChangeId>>> + use<> {
        self.db.call(|db: &mut Connection| {
            let last = db
                .prepare_cached("SELECT max(id) FROM assistant_change")?
                .query_row([], |row| row.get::<_, Option<Uuid>>(0))?;
            Ok(last.map(ChangeId))
        })
    }

    /// Returns the changes of the assistants after the change `last`, the oldest first. `None` gives all
    /// the changes.
    pub fn changes_after(
        &self,
        last: Option<ChangeId>,
    ) -> impl Future<Output = Result<Vec<AssistantChange>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let mut pages = db.prepare_cached(
                "SELECT DISTINCT page_id FROM assistant_cell \
                 WHERE change_id = ?1 AND page_id IS NOT NULL",
            )?;
            let mut changes = db
                .prepare_cached(
                    "SELECT id, author, summary, made_at FROM assistant_change \
                     WHERE id > coalesce(?1, x'') ORDER BY id",
                )?
                .query_map([last.map(|last| last.0)], |row| {
                    Ok(AssistantChange {
                        id: ChangeId(row.get(0)?),
                        author: row.get(1)?,
                        summary: row.get(2)?,
                        made: time(row.get(3)?),
                        pages: Vec::new(),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for change in &mut changes {
                change.pages = pages
                    .query_map([change.id.0], |row| row.get(0).map(PageId))?
                    .collect::<rusqlite::Result<_>>()?;
            }
            Ok(changes)
        })
    }

    /// Returns the marked blocks of the page `page`, each with the assistant that changed it.
    pub fn marks(
        &self,
        page: PageId,
    ) -> impl Future<Output = Result<HashMap<BlockId, String>>> + use<> {
        self.db.call(move |db: &mut Connection| {
            let marks = db
                .prepare_cached(
                    "SELECT block_id, author FROM block CROSS JOIN assistant_mark \
                     ON block_id = block.id WHERE page_id = ?1",
                )?
                .query_map([page.0], |row| {
                    Ok((BlockId::from_uuid(row.get(0)?), row.get(1)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(marks)
        })
    }

    /// Removes the marks of `blocks`, because the user saw them. Only an app of the user calls it.
    pub fn seen(&self, blocks: Vec<BlockId>) -> impl Future<Output = Result<()>> + use<> {
        let by_user = self.db.author().is_none();
        self.db.unguarded().write(move |db: &Connection| {
            if !by_user {
                return Err(Error::OnlyTheUser);
            }
            let mut remove = db.prepare_cached("DELETE FROM assistant_mark WHERE block_id = ?1")?;
            for block in blocks {
                remove.execute([block.uuid()])?;
            }
            Ok(())
        })
    }
}
