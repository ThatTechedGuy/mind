//! The signatures of the permissions module: where an agent can write (PRD A4).

use std::error::Error;
use std::fmt;

use crate::contract::authors::AgentName;
use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::paths::VaultPath;
use crate::contract::timestamp::Timestamp;

/// The permission mode of a vault for agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AgentPermissionMode {
    /// An agent can read and cannot write.
    ReadOnly,
    /// The open app asks the user before each write operation of an agent.
    #[default]
    AskBeforeWrite,
    /// An agent can write with no question.
    FullWrite,
}

/// The permissions of a vault for agents.
///
/// The Mac keeps them in the app support folder, not in the vault. Thus an agent cannot
/// change them through `mind mcp`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct AgentPermissions {
    mode: AgentPermissionMode,
    allowed_folders: Vec<VaultPath>,
}

impl AgentPermissions {
    /// Makes the permissions. An agent can write only in `allowed_folders` and below them.
    /// The vault folder in the list allows the full vault.
    pub fn new(mode: AgentPermissionMode, allowed_folders: Vec<VaultPath>) -> Self {
        Self {
            mode,
            allowed_folders,
        }
    }

    /// Returns the permission mode.
    pub fn mode(&self) -> AgentPermissionMode {
        self.mode
    }

    /// Returns the folders where an agent can write.
    pub fn allowed_folders(&self) -> &[VaultPath] {
        &self.allowed_folders
    }
}

/// The reason why an agent cannot write a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgentWriteRefusal {
    /// The vault is in read-only mode.
    ReadOnlyMode,
    /// The file is not in an allowed folder.
    FolderNotAllowed,
    /// The vault is in "ask before write" mode and the app is closed.
    AppClosed,
    /// The user answered no.
    RefusedByUser,
    /// The user gave no answer in the time limit.
    NotAnswered,
}

/// The error for a write operation that an agent cannot do.
#[derive(Debug)]
pub enum AgentWriteError {
    /// The permissions do not allow the write operation.
    Refused(AgentWriteRefusal),
    /// Mind cannot read the permissions or the answer of the user.
    StateDatabase(LocalDatabaseError),
}

impl fmt::Display for AgentWriteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::Refused(AgentWriteRefusal::ReadOnlyMode) => "the vault is in read-only mode",
            Self::Refused(AgentWriteRefusal::FolderNotAllowed) => {
                "the file is not in an allowed folder"
            }
            Self::Refused(AgentWriteRefusal::AppClosed) => {
                "the app is closed and cannot ask the user"
            }
            Self::Refused(AgentWriteRefusal::RefusedByUser) => "the user answered no",
            Self::Refused(AgentWriteRefusal::NotAnswered) => "the user gave no answer",
            Self::StateDatabase(_) => "the permissions are not available",
        };
        write!(formatter, "the agent cannot write: {reason}")
    }
}

impl Error for AgentWriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Refused(_) => None,
            Self::StateDatabase(cause) => Some(cause),
        }
    }
}

/// Reads and writes the agent permissions of a vault. Only the app writes them.
pub trait AgentPermissionSettings {
    /// Returns the permissions. A vault with no saved permissions has the default values:
    /// "ask before write" and no allowed folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the app support folder fails.
    fn read_agent_permissions(&self) -> Result<AgentPermissions, LocalDatabaseError>;

    /// Puts new permissions in the place of the permissions.
    ///
    /// # Errors
    ///
    /// Returns an error if the app support folder fails.
    fn write_agent_permissions(
        &mut self,
        permissions: &AgentPermissions,
    ) -> Result<(), LocalDatabaseError>;
}

/// Examines each write operation of an agent. `mind mcp` and the `mind` CLI call it before
/// they use the write path.
///
/// Each implementation must keep this behaviour:
/// - A write operation outside the allowed folders fails in each mode.
/// - In "ask before write" mode, it adds a row to `agent_write_requests` and waits for the
///   answer of the user. It fails immediately when the app is closed.
/// - It gives no function that deletes a file.
pub trait AgentWriteGate {
    /// Returns `Ok` when the agent can write the file now.
    ///
    /// # Errors
    ///
    /// Returns the refusal, or an error if `state.db` fails.
    fn request_agent_write(
        &mut self,
        agent: &AgentName,
        file: &VaultPath,
        time: Timestamp,
    ) -> Result<(), AgentWriteError>;
}

/// The number of one write request in `state.db`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AgentWriteRequestId(i64);

impl AgentWriteRequestId {
    /// Makes an ID from the value of the column `request_id`.
    pub const fn from_number(number: i64) -> Self {
        Self(number)
    }

    /// Returns the value for the column `request_id`.
    pub const fn as_number(self) -> i64 {
        self.0
    }
}

/// One write operation that an agent asks for, in "ask before write" mode.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AgentWriteRequest {
    id: AgentWriteRequestId,
    agent: AgentName,
    file: VaultPath,
}

impl AgentWriteRequest {
    /// Makes a write request.
    pub fn new(id: AgentWriteRequestId, agent: AgentName, file: VaultPath) -> Self {
        Self { id, agent, file }
    }

    /// Returns the ID of the request.
    pub fn id(&self) -> AgentWriteRequestId {
        self.id
    }

    /// Returns the agent that asks.
    pub fn agent(&self) -> &AgentName {
        &self.agent
    }

    /// Returns the file that the agent wants to write.
    pub fn file(&self) -> &VaultPath {
        &self.file
    }
}

/// The answer of the user to a write request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgentWriteAnswer {
    /// The agent can do this write operation.
    Allowed,
    /// The agent cannot do this write operation.
    Refused,
}

/// The side of the open app in "ask before write" mode: it shows each request and writes the
/// answer of the user.
pub trait AgentWriteApprovals {
    /// Tells `state.db` that the app is open at `time`. Call it at a regular interval.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn record_open_app(&mut self, time: Timestamp) -> Result<(), LocalDatabaseError>;

    /// Returns each request that has no answer. The oldest request comes first.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn list_unanswered_write_requests(&self) -> Result<Vec<AgentWriteRequest>, LocalDatabaseError>;

    /// Writes the answer of the user to one request.
    ///
    /// # Errors
    ///
    /// Returns an error if `state.db` fails.
    fn answer_write_request(
        &mut self,
        request: AgentWriteRequestId,
        answer: AgentWriteAnswer,
        time: Timestamp,
    ) -> Result<(), LocalDatabaseError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_permissions_ask_before_each_write_and_allow_no_folder() {
        let permissions = AgentPermissions::default();
        assert_eq!(permissions.mode(), AgentPermissionMode::AskBeforeWrite);
        assert!(permissions.allowed_folders().is_empty());
    }

    #[test]
    fn permissions_keep_the_mode_and_the_allowed_folders() {
        let folder = VaultPath::new("Projects").unwrap();
        let permissions =
            AgentPermissions::new(AgentPermissionMode::FullWrite, vec![folder.clone()]);
        assert_eq!(permissions.mode(), AgentPermissionMode::FullWrite);
        assert_eq!(permissions.allowed_folders(), [folder]);
    }

    #[test]
    fn write_request_gives_its_agent_and_its_file() {
        let request = AgentWriteRequest::new(
            AgentWriteRequestId::from_number(3),
            AgentName::new("Claude Code"),
            VaultPath::new("Plan.md").unwrap(),
        );
        assert_eq!(request.id().as_number(), 3);
        assert_eq!(request.agent().as_str(), "Claude Code");
        assert_eq!(request.file().as_str(), "Plan.md");
    }

    #[test]
    fn error_message_gives_the_refusal() {
        let error = AgentWriteError::Refused(AgentWriteRefusal::FolderNotAllowed);
        assert_eq!(
            error.to_string(),
            "the agent cannot write: the file is not in an allowed folder"
        );
        assert!(error.source().is_none());
    }
}
