//! What: This file is responsible for a page in the Trash, as the Trash screen shows it.
//! Why: the user restores or deletes what they moved to the Trash: a page with all that is inside it.
//! How: a `TrashedPage` is one branch: the page at the top, and the pages that went with it in the same
//! step. The apps show only the top page. A database and its rows are one branch also, because the rows
//! are pages inside it.

use std::time::{Duration, SystemTime};

use crate::{Page, PageId};

/// The number of days that the Trash keeps a page.
pub const TRASH_DAYS: u64 = 30;

/// One day.
const DAY: u64 = 24 * 60 * 60;

/// The time that the Trash keeps a page.
pub(crate) const TRASH_TIME: Duration = Duration::from_secs(TRASH_DAYS * DAY);

/// A branch of pages that went to the Trash in one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashedPage {
    pub(crate) page: Page,
    pub(crate) trashed: SystemTime,
    pub(crate) step: Vec<PageId>,
    pub(crate) inside: usize,
    pub(crate) found: Option<String>,
}

impl TrashedPage {
    /// The page at the top of the branch.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The time that the branch went to the Trash.
    pub fn trashed(&self) -> SystemTime {
        self.trashed
    }

    /// The page and the pages that went with it, for `PagesService::restore`. A page inside it that was
    /// in the Trash before stays there.
    pub fn step(&self) -> &[PageId] {
        &self.step
    }

    /// The number of pages that go with the page when `PagesService::delete` deletes it: all the pages
    /// inside it that are in the Trash, also the ones that were there before.
    pub fn inside(&self) -> usize {
        self.inside
    }

    /// The title of a page inside it that matches the search text, when its own title does not.
    pub fn found(&self) -> Option<&str> {
        self.found.as_deref()
    }

    /// The number of days until Mind deletes the branch, from 1 on the last day.
    pub fn days_left(&self, now: SystemTime) -> u64 {
        // A time in the future, from a clock that was wrong, counts as now.
        let since = now.duration_since(self.trashed).unwrap_or_default();
        let left = TRASH_TIME.saturating_sub(since);
        left.as_secs().div_ceil(DAY).max(1)
    }
}
