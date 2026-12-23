//! What: This file is responsible for the search of the notes. The search window and the Library
//! of the iPhone app use it.
//! Why: the core gives the rows in batches, thus a list of 50,000 notes shows at once.
//! How: `Store::search` makes a `Search`, and each call of `next_batch` gives the next rows. The
//! records copy the query and the rows of `mind-core`.

use std::{sync::Mutex, time::SystemTime};

use boltffi::*;
use mind_core::{
    DateChoice, Direction, PageCursor, PageOrder, PageQuery, PageRow, PagesService, Recency,
    time_ago,
};

use crate::{MindError, Note, lock};

/// A part of a title, in bytes of its UTF-8 text.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// One note in a search or in the Library.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct NoteRow {
    /// The note.
    pub note: Note,
    /// The time of the last change, such as "5m ago".
    pub edited: String,
    /// The group of the note in the list of recent notes.
    pub recency: RecencyGroup,
    /// The parts of the title that match the search text, to show in bold.
    pub highlights: Vec<TextRange>,
}

impl NoteRow {
    fn new(row: &PageRow, now: SystemTime) -> Self {
        Self {
            note: row.page().into(),
            edited: time_ago(row.edited(), now),
            recency: Recency::of(row.last_visit(), now).into(),
            highlights: row
                .highlights()
                .iter()
                .map(|range| TextRange {
                    start: range.start as u32,
                    end: range.end as u32,
                })
                .collect(),
        }
    }
}

/// The group of a note by the day that the user last worked with it.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecencyGroup {
    /// Today.
    Today,
    /// Yesterday.
    Yesterday,
    /// One of the 6 days before yesterday.
    PastWeek,
    /// One of the 23 days before those.
    PastMonth,
    /// Earlier.
    Older,
}

impl From<Recency> for RecencyGroup {
    fn from(recency: Recency) -> Self {
        match recency {
            Recency::Today => Self::Today,
            Recency::Yesterday => Self::Yesterday,
            Recency::PastWeek => Self::PastWeek,
            Recency::PastMonth => Self::PastMonth,
            Recency::Older => Self::Older,
        }
    }
}

/// The order of a search.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchOrder {
    /// The best title matches first, then the most recent.
    BestMatch,
    /// By title, A to Z.
    TitleAscending,
    /// By title, Z to A.
    TitleDescending,
    /// The last changed first.
    EditedNewest,
    /// The last changed last.
    EditedOldest,
    /// The newest first.
    CreatedNewest,
    /// The oldest first.
    CreatedOldest,
    /// Only the notes that the app showed, the most recent first.
    RecentlyOpened,
}

impl From<SearchOrder> for PageOrder {
    fn from(order: SearchOrder) -> Self {
        match order {
            SearchOrder::BestMatch => Self::BestMatch,
            SearchOrder::TitleAscending => Self::Title(Direction::Ascending),
            SearchOrder::TitleDescending => Self::Title(Direction::Descending),
            SearchOrder::EditedNewest => Self::Edited(Direction::Descending),
            SearchOrder::EditedOldest => Self::Edited(Direction::Ascending),
            SearchOrder::CreatedNewest => Self::Created(Direction::Descending),
            SearchOrder::CreatedOldest => Self::Created(Direction::Ascending),
            SearchOrder::RecentlyOpened => Self::RecentlyOpened,
        }
    }
}

/// The Date filter of a search: the notes changed since the start of a day.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFilter {
    /// Since the start of today.
    Today,
    /// Today and the 6 days before it.
    LastWeek,
    /// Today and the 29 days before it.
    LastMonth,
}

impl From<DateFilter> for DateChoice {
    fn from(filter: DateFilter) -> Self {
        match filter {
            DateFilter::Today => Self::Today,
            DateFilter::LastWeek => Self::LastWeek,
            DateFilter::LastMonth => Self::LastMonth,
        }
    }
}

/// What a search finds.
#[data]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// The search text. Empty finds all the notes.
    pub text: String,
    /// The order of the rows.
    pub order: SearchOrder,
    /// Only the notes changed in this range, or `nil` for all.
    pub date: Option<DateFilter>,
    /// Only the favourites.
    pub favourites_only: bool,
}

/// A search that returns its rows in batches, as a list scrolls.
#[export]
pub struct Search {
    pages: PagesService,
    query: PageQuery,
    /// Where the next batch starts: `Some(None)` before the first batch, `None` after the last.
    next: Mutex<Option<Option<PageCursor>>>,
}

impl Search {
    /// A search for `query` that did not start.
    pub(crate) fn new(pages: PagesService, query: SearchQuery) -> Self {
        Self {
            pages,
            query: PageQuery {
                text: query.text,
                order: query.order.into(),
                date: query
                    .date
                    .map(|filter| DateChoice::from(filter).range(SystemTime::now())),
                favourites_only: query.favourites_only,
            },
            next: Mutex::new(Some(None)),
        }
    }
}

#[export]
impl Search {
    /// Whether the list shows the rows in groups by their `recency`, such as "Today".
    pub fn grouped(&self) -> bool {
        self.query.is_grouped()
    }

    /// The next batch of rows. An empty list means that no more rows match. Call it again only
    /// after the last call returned.
    pub async fn next_batch(&self) -> Result<Vec<NoteRow>, MindError> {
        let Some(after) = *lock(&self.next) else {
            return Ok(Vec::new());
        };
        let batch = self.pages.find(self.query.clone(), after).await?;
        *lock(&self.next) = batch.next.map(Some);
        let now = SystemTime::now();
        Ok(batch
            .rows
            .iter()
            .map(|row| NoteRow::new(row, now))
            .collect())
    }
}
