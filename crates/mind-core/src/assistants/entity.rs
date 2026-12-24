//! What: This file is responsible for the access of the assistants, as the settings show it. It also
//! defines the id of a request.
//! Why: the settings, the guard, and the `mind` command must read the access in the same way.
//! How: plain values. The numbers of the modes are in the database, thus they never change.

use std::collections::BTreeSet;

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

/// The id of a change that an assistant asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub(crate) Uuid);
