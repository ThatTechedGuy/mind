//! The signatures of the state module: the changes of agents that `state.db` keeps (PRD A3, A6).

use crate::contract::authors::AuthorTag;
use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::paths::PagePath;

/// The number of one agent change in `state.db`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AgentChangeId(i64);

impl AgentChangeId {
    /// Makes an ID from the value of the column `change_id`.
    pub const fn from_number(number: i64) -> Self {
        Self(number)
    }

    /// Returns the value for the column `change_id`.
    pub const fn as_number(self) -> i64 {
        self.0
    }
}

/// One write operation of an agent on a page.
///
/// The app marks the blocks of `text_after` that are not in `text_before`. To undo the change,
/// the app merges with `text_after` as the base and `text_before` as one side.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentChange {
    id: AgentChangeId,
    page: PagePath,
    author_tag: AuthorTag,
    text_before: Option<String>,
    text_after: String,
}

impl AgentChange {
    /// Makes an agent change. `text_before` is `None` when the agent made the page.
    pub fn new(
        id: AgentChangeId,
        page: PagePath,
        author_tag: AuthorTag,
        text_before: Option<String>,
        text_after: String,
    ) -> Self {
        Self {
            id,
            page,
            author_tag,
            text_before,
            text_after,
        }
    }

    /// Returns the ID of the change.
    pub fn id(&self) -> AgentChangeId {
        self.id
    }

    /// Returns the page that the agent changed.
    pub fn page(&self) -> &PagePath {
        &self.page
    }

    /// Returns the agent and the time of the change.
    pub fn author_tag(&self) -> &AuthorTag {
        &self.author_tag
    }

    /// Returns the page text before the change, or `None` when the agent made the page.
    pub fn text_before(&self) -> Option<&str> {
        self.text_before.as_deref()
    }

    /// Returns the page text that the agent wrote.
    pub fn text_after(&self) -> &str {
        &self.text_after
    }
}

/// Reads and removes the agent changes of `state.db`.
///
/// The write path adds the rows. See [`VaultWriter::write_page_text`].
///
/// [`VaultWriter::write_page_text`]: crate::contract::vault_writes::VaultWriter::write_page_text
pub trait AgentChangeLog {
    /// Returns the agent changes of one page. The oldest change comes first.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn list_agent_changes(&self, page: &PagePath) -> Result<Vec<AgentChange>, LocalDatabaseError>;

    /// Removes one agent change, after the user accepts it or after an undo of it.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn remove_agent_change(&mut self, change: AgentChangeId) -> Result<(), LocalDatabaseError>;

    /// Gives the agent changes of a page to its new path, after a move or a rename.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn move_agent_changes(
        &mut self,
        page: &PagePath,
        new_page: &PagePath,
    ) -> Result<(), LocalDatabaseError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::authors::{AgentName, Author};
    use crate::contract::timestamp::Timestamp;

    #[test]
    fn agent_change_keeps_the_two_texts_and_the_author_tag() {
        let author_tag = AuthorTag::new(
            Author::Agent(AgentName::new("Amp")),
            Timestamp::from_unix_milliseconds(1_796_515_200_000),
        );
        let change = AgentChange::new(
            AgentChangeId::from_number(7),
            PagePath::new("Plan.md").unwrap(),
            author_tag.clone(),
            None,
            String::from("New page\n"),
        );
        assert_eq!(change.id().as_number(), 7);
        assert_eq!(change.page().as_str(), "Plan.md");
        assert_eq!(change.author_tag(), &author_tag);
        assert_eq!(change.text_before(), None);
        assert_eq!(change.text_after(), "New page\n");
    }
}
