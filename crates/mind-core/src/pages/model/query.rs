//! What: This file is responsible for the question that a list of pages asks the database, and its
//! answer. The question has the search text, the order, and the filters. The answer is one batch of
//! rows.
//! Why: the search window and the Library show the same pages in the same ways. One query type
//! serves both, thus the two lists agree and the SQL is in one place.
//! How: the app fills a `PageQuery` and calls `PagesService::find`. The database returns 50 rows
//! and a cursor for the next 50, thus a list of any length opens at once and loads more as it
//! scrolls.

use std::{
    collections::HashSet,
    ops::Range,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{Page, PageId};

/// What to find, and in which order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageQuery {
    /// The search text. Empty means all the pages. Otherwise, a page matches when its title
    /// has the letters of the text in their order ("mtg" finds "Meeting notes"), or when
    /// its text has words that start with each word of the text. A word with one typing error
    /// also matches: "meetnig" finds "meeting".
    pub text: String,
    /// The order of the rows.
    pub order: PageOrder,
    /// Only the pages that were made or changed in this range.
    pub date: Option<DateRange>,
    /// Only the favourites.
    pub favourites_only: bool,
    /// Match the search text only with the titles, such as for a link to a page.
    pub titles_only: bool,
}

impl PageQuery {
    /// Whether a list shows the rows in groups by `Recency`, such as "Today": only with no
    /// search text and the default order, as in Notion.
    pub fn is_grouped(&self) -> bool {
        self.text.trim().is_empty() && self.order == PageOrder::BestMatch
    }
}

/// The order of the rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageOrder {
    /// With search text: the best title matches first, then the pages that match only in
    /// their text. With no text, and between equal matches: the pages that were opened or
    /// changed most recently first.
    #[default]
    BestMatch,
    /// By title, as a person reads it: with no difference between capital and small letters,
    /// and numbers in their order ("Note 2" before "Note 10"). Pages with no title come last.
    Title(Direction),
    /// By the time of the last change.
    Edited(Direction),
    /// By the time that the page was made.
    Created(Direction),
    /// By the time that a tab last showed the page. The pages that no tab showed count as the
    /// oldest.
    Visited(Direction),
    /// Only the pages that a tab showed, the most recent first.
    RecentlyOpened,
}

/// The direction of an order. The names of the variants are in the settings of the views of a
/// database, thus they do not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Smallest first: A to Z, or oldest first.
    Ascending,
    /// Largest first: Z to A, or newest first.
    Descending,
}

/// A range of times for one of the times of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRange {
    /// The time of the page that must be in the range.
    pub field: DateField,
    /// The start of the range.
    pub from: SystemTime,
    /// The end of the range. `None` means no end.
    pub to: Option<SystemTime>,
}

/// A time of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateField {
    /// The time that the page was made.
    Created,
    /// The time of the last change.
    Edited,
}

/// Where the next batch starts. Give `PageBatch::next` back to `PagesService::find` with the same
/// query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageCursor(pub(crate) usize);

/// One batch of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageBatch {
    /// The rows, in the order of the query.
    pub rows: Vec<PageRow>,
    /// The cursor of the next batch. `None` means that no more rows match.
    pub next: Option<PageCursor>,
}

impl PageBatch {
    /// Adds the rows of this next batch after `rows`, without the pages that `rows` already
    /// shows. A batch starts at a row number. When a page moves up in the order after the
    /// first batch, such as when the user opens it, the next batch starts one row early, and
    /// its first row is a page that the list already shows.
    pub fn append_to(self, rows: &mut Vec<PageRow>) {
        let shown: HashSet<PageId> = rows.iter().map(|row| row.page.id).collect();
        rows.extend(
            self.rows
                .into_iter()
                .filter(|row| !shown.contains(&row.page.id)),
        );
    }
}

/// One page in a list, with the times and the facts that the lists show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRow {
    pub(crate) page: Page,
    pub(crate) edited_ms: i64,
    pub(crate) opened_ms: Option<i64>,
    pub(crate) highlights: Vec<Range<usize>>,
    pub(crate) line: Option<FoundLine>,
}

/// The line of the text of a page that matches the search text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoundLine {
    /// The text of the line. A long line is cut around the match, with "…" at a cut start.
    pub text: String,
    /// The words that match, as byte ranges of `text`.
    pub highlights: Vec<Range<usize>>,
}

impl PageRow {
    /// The page: its id and its title.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Puts a newer copy of the page in the row, such as after a rename in another view, thus
    /// a list keeps its rows and does not ask the database again. A new title drops the
    /// highlights, because they point into the old title.
    pub fn set_page(&mut self, page: Page) {
        if page.title() != self.page.title() {
            self.highlights.clear();
        }
        self.page = page;
    }

    /// The time of the last change.
    pub fn edited(&self) -> SystemTime {
        time(self.edited_ms)
    }

    /// The time that a tab last showed the page. `None` means never.
    pub fn opened(&self) -> Option<SystemTime> {
        self.opened_ms.map(time)
    }

    /// The later of the last change and the last open: when the user last worked with the
    /// page. The search window groups its rows by this time.
    pub fn last_visit(&self) -> SystemTime {
        time(self.edited_ms.max(self.opened_ms.unwrap_or(0)))
    }

    /// Whether the page is a favourite.
    pub fn favourite(&self) -> bool {
        self.page.favourite().is_some()
    }

    /// The parts of the title that match the search text, as byte ranges of the title, thus a
    /// view can show them in bold. Empty when the page matched only in its text.
    pub fn highlights(&self) -> &[Range<usize>] {
        &self.highlights
    }

    /// The line of the text that matches, when the page did not match in its title alone.
    pub fn line(&self) -> Option<&FoundLine> {
        self.line.as_ref()
    }
}

/// A time from the database: milliseconds since 1970.
pub(crate) fn time(milliseconds: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(milliseconds.max(0) as u64)
}

/// A time for the database: milliseconds since 1970.
pub(crate) fn milliseconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{PageBatch, PageRow};
    use crate::{Page, PageId};

    fn row(id: u128) -> PageRow {
        PageRow {
            page: Page {
                id: PageId(Uuid::from_u128(id)),
                title: String::new(),
                icon: None,
                favourite: None,
                parent: None,
                tree_key: String::new(),
                is_database: false,
            },
            edited_ms: 0,
            opened_ms: None,
            highlights: Vec::new(),
            line: None,
        }
    }

    #[test]
    fn a_next_batch_leaves_out_the_pages_that_the_list_shows() {
        let mut rows = vec![row(1), row(2), row(3)];
        let batch = PageBatch {
            rows: vec![row(3), row(4), row(1), row(5)],
            next: None,
        };
        batch.append_to(&mut rows);
        let ids: Vec<u128> = rows.iter().map(|row| row.page.id.0.as_u128()).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5]);
    }
}
