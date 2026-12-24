//! What: This file is responsible for the access of the assistants, as the settings show it. It also
//! defines the id of a request.
//! Why: the settings, the guard, and the `mind` command must read the access in the same way.
//! How: plain values. The numbers of the modes are in the database, thus they never change.

use std::{collections::BTreeSet, time::SystemTime};

use uuid::Uuid;

use crate::PageId;

/// What assistants can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    /// Assistants cannot change anything.
    OnlyRead,
    /// The user says yes or no to each change, while Mind is open.
    Ask,
    /// Assistants change the pages, and the user can undo each change.
    Free,
}

impl AccessMode {
    /// The number of the mode in the database.
    pub(super) fn code(self) -> u8 {
        match self {
            Self::OnlyRead => 0,
            Self::Ask => 1,
            Self::Free => 2,
        }
    }

    /// The mode with this number. An unknown number, such as in a damaged file, gives the least access.
    pub(super) fn from_code(code: i64) -> Self {
        match code {
            1 => Self::Ask,
            2 => Self::Free,
            _ => Self::OnlyRead,
        }
    }
}

/// The access that the user gives to assistants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// What assistants can do.
    pub mode: AccessMode,
    /// The pages in which assistants can write, with all the pages inside them. `None` is everywhere.
    pub pages: Option<BTreeSet<PageId>>,
}

/// The id of a change that an assistant made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChangeId(pub(crate) Uuid);

// An app that keeps ids in its own types turns them into UUIDs and back.
impl From<Uuid> for ChangeId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<ChangeId> for Uuid {
    fn from(id: ChangeId) -> Self {
        id.0
    }
}

/// A change that an assistant made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantChange {
    /// The id, for Undo.
    pub id: ChangeId,
    /// The name of the assistant.
    pub author: String,
    /// What the assistant did, such as "Rename “Plan” to “Goals”".
    pub summary: String,
    /// The time of the change.
    pub made: SystemTime,
    /// The pages that changed. A changed value of a database is a change of its row.
    pub pages: Vec<PageId>,
}

/// A change that an assistant asks for in the mode "ask".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The id, for the answer.
    pub id: RequestId,
    /// The name of the assistant.
    pub author: String,
    /// What the assistant wants to do, such as "Move “Plan” to the Trash".
    pub summary: String,
}

/// The state of a request, as the assistant sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestState {
    /// No open app showed the question yet.
    Sent,
    /// The user sees the question.
    Seen,
    /// The user said yes.
    Allowed,
    /// The user said no, or the question is too old.
    Refused,
}

/// The id of a change that an assistant asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub(crate) Uuid);
