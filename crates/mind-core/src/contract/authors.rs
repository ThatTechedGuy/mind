//! The author of a change to the vault (PRD A6).

use crate::contract::timestamp::Timestamp;

/// The name that an agent gives for itself, for example `Claude Code`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentName(String);

impl AgentName {
    /// Makes an agent name.
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// Returns the name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The person or the program that makes a change to the vault.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Author {
    /// The owner of the vault, in the Mac app or in the iPhone app.
    User,
    /// A coding agent that writes through `mind mcp` or through the `mind` CLI.
    Agent(AgentName),
}

/// The author and the time of one change to the vault.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AuthorTag {
    author: Author,
    time: Timestamp,
}

impl AuthorTag {
    /// Makes an author tag.
    pub fn new(author: Author, time: Timestamp) -> Self {
        Self { author, time }
    }

    /// Returns the author of the change.
    pub fn author(&self) -> &Author {
        &self.author
    }

    /// Returns the time of the change.
    pub fn time(&self) -> Timestamp {
        self.time
    }
}
