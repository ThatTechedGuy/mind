//! What: This file is responsible for the API of `mind-core` for the iPhone app. The API has the
//! notes, their search, and their changes. It gives them as Swift types and `async` methods.
//! Why: the iPhone app draws its own UI in SwiftUI, and gets the same notes, rules, and
//! database as the Mac app. BoltFFI makes the Swift code from this crate.
//! How: `Store` opens the database and has one method for each call of the services. The
//! records copy the values of `mind-core` into types with public fields, because a Swift
//! struct needs them. The futures of `mind-core` need no async runtime, thus the methods only
//! await them. Each time is a `Date` in Swift, and each id a `UUID`.

use std::{sync::Mutex, time::SystemTime};

use boltffi::*;
use mind_core::{
    DateChoice, Direction, Page, PageCursor, PageOrder, PageQuery, PageRow, PagesService,
    PeopleService, Recency,
};
use uuid::Uuid;

boltffi::scaffolding!();

/// An error of the store. Swift throws it.
#[error]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MindError {
    /// The database failed, such as on a full disk. The message tells why.
    Database {
        /// The error and its causes.
        message: String,
    },
    /// A newer version of Mind made this database. This version must not write to it.
    NewerSchema {
        /// The schema version in the file.
        found: u32,
        /// The newest schema version that this build knows.
        known: u32,
    },
}

impl From<mind_core::Error> for MindError {
    fn from(error: mind_core::Error) -> Self {
        match error {
            mind_core::Error::NewerSchema { found, known } => Self::NewerSchema { found, known },
            error => Self::Database {
                message: mind_core::full_message(&error),
            },
        }
    }
}

/// A note as a list shows it.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// The id of the note. It does not change.
    pub id: Uuid,
    /// The title. Empty means "Untitled".
    pub title: String,
    /// The time that the note became a favourite, or `nil`.
    pub favourite: Option<SystemTime>,
    /// The icon, such as an emoji, or `nil` for the page icon.
    pub icon: Option<String>,
    /// The time that the note was made.
    pub created: SystemTime,
}

impl From<&Page> for Note {
    fn from(page: &Page) -> Self {
        Self {
            id: page.id().into(),
            title: page.title().to_owned(),
            favourite: page.favourite(),
            icon: page.icon().map(str::to_owned),
            created: page.created(),
        }
    }
}

/// A note with its text, for the view of an open note.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct NoteText {
    /// The note.
    pub note: Note,
    /// The text of each paragraph, in their order. A note has at least one.
    pub paragraphs: Vec<String>,
}

/// The facts that the menu of a note shows.
#[data]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteStats {
    /// The time of the last change.
    pub edited: SystemTime,
    /// The count of the words of the text.
    pub words: u64,
    /// The count of the characters of the text.
    pub characters: u64,
}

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
    /// The time of the last change.
    pub edited: SystemTime,
    /// The time that the app last showed the note, or `nil`.
    pub opened: Option<SystemTime>,
    /// The group of the note in the list of recent notes.
    pub recency: RecencyGroup,
    /// The parts of the title that match the search text, to show in bold.
    pub highlights: Vec<TextRange>,
}

impl NoteRow {
    fn new(row: &PageRow, now: SystemTime) -> Self {
        Self {
            note: row.page().into(),
            edited: row.edited(),
            opened: row.opened(),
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

/// The notes database of the app.
#[export]
pub struct Store {
    pages: PagesService,
    people: PeopleService,
}

#[export]
impl Store {
    /// Opens the database at `path`, and makes the file and its folder if they are not there.
    /// It waits for the file, thus call it one time, before the first view.
    pub fn open(path: &str) -> Result<Self, MindError> {
        let db = mind_core::Database::open(path)?;
        Ok(Self {
            pages: PagesService::new(&db),
            people: PeopleService::new(&db),
        })
    }

    /// All the notes that are not in the Trash, oldest first.
    pub async fn notes(&self) -> Result<Vec<Note>, MindError> {
        Ok(self.pages.list().await?.iter().map(Note::from).collect())
    }

    /// The favourite notes, in the order that the user gave them.
    pub async fn favourites(&self) -> Result<Vec<Note>, MindError> {
        let pages = self.pages.list().await?;
        Ok(Page::favourites(&pages)
            .into_iter()
            .map(Note::from)
            .collect())
    }

    /// The note `id` with its text. It counts as opened now.
    pub async fn open_note(&self, id: Uuid) -> Result<NoteText, MindError> {
        let (page, document) = self.pages.open(id.into()).await?;
        Ok(NoteText {
            note: (&page).into(),
            paragraphs: document
                .blocks()
                .iter()
                .map(|block| block.text().to_owned())
                .collect(),
        })
    }

    /// The facts of the note `id` that its menu shows.
    pub async fn stats(&self, id: Uuid) -> Result<NoteStats, MindError> {
        let stats = self.pages.stats(id.into()).await?;
        Ok(NoteStats {
            edited: stats.edited(),
            words: stats.words() as u64,
            characters: stats.characters() as u64,
        })
    }

    /// Makes a new empty note.
    pub async fn create(&self) -> Result<Note, MindError> {
        Ok((&self.pages.create(None).await?).into())
    }

    /// Makes a copy of the note `id` and its text.
    pub async fn duplicate(&self, id: Uuid) -> Result<Note, MindError> {
        let (copy, _) = self.pages.duplicate(id.into()).await?;
        Ok((&copy).into())
    }

    /// Gives the note `id` a new title.
    pub async fn rename(&self, id: Uuid, title: String) -> Result<(), MindError> {
        Ok(self.pages.rename(id.into(), &title).await?)
    }

    /// Gives the note `id` a new icon, or removes it with `nil`.
    pub async fn set_icon(&self, id: Uuid, icon: Option<String>) -> Result<(), MindError> {
        Ok(self.pages.set_icon(id.into(), icon.as_deref()).await?)
    }

    /// Adds the note `id` to the favourites, or removes it.
    pub async fn set_favourite(&self, id: Uuid, favourite: bool) -> Result<(), MindError> {
        self.pages
            .set_favourites(vec![id.into()], favourite)
            .await?;
        Ok(())
    }

    /// Moves the note `id` to the Trash, with the notes inside it.
    pub async fn trash(&self, id: Uuid) -> Result<(), MindError> {
        self.pages.trash(vec![id.into()]).await?;
        Ok(())
    }

    /// Takes the notes out of the Trash, such as for Undo after a move to the Trash.
    pub async fn restore(&self, ids: Vec<Uuid>) -> Result<(), MindError> {
        self.pages
            .restore(ids.into_iter().map(Into::into).collect())
            .await?;
        Ok(())
    }

    /// The name of the user. Empty until the app or the user gives one.
    pub async fn my_name(&self) -> Result<String, MindError> {
        Ok(self.people.me().await?.name().to_owned())
    }

    /// Gives the user a new name.
    pub async fn set_my_name(&self, name: String) -> Result<(), MindError> {
        Ok(self.people.set_my_name(&name).await?)
    }

    /// Starts a search. Call `next_batch` on it for the rows, 50 at a time.
    pub fn search(&self, query: SearchQuery) -> Search {
        Search {
            pages: self.pages.clone(),
            query: PageQuery {
                text: query.text,
                order: query.order.into(),
                date: query
                    .date
                    .map(|filter| DateChoice::from(filter).range(SystemTime::now())),
                favourites_only: query.favourites_only,
                titles_only: false,
            },
            next: Mutex::new(Some(None)),
        }
    }
}

/// A search that returns its rows in batches, as a list scrolls.
#[export]
pub struct Search {
    pages: PagesService,
    query: PageQuery,
    /// Where the next batch starts: `Some(None)` before the first batch, `None` after the last.
    next: Mutex<Option<Option<PageCursor>>>,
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
        let Some(after) = *self
            .next
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
        else {
            return Ok(Vec::new());
        };
        let batch = self.pages.find(self.query.clone(), after).await?;
        *self
            .next
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = batch.next.map(Some);
        let now = SystemTime::now();
        Ok(batch
            .rows
            .iter()
            .map(|row| NoteRow::new(row, now))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use super::{SearchOrder, SearchQuery, Store, TextRange};

    #[test]
    fn a_note_made_through_the_store_is_found_in_batches() {
        let folder = env::temp_dir().join(format!("mind-ffi-{}", Uuid::now_v7()));
        let store = Store::open(folder.join("mind.db").to_str().unwrap()).unwrap();
        let note = block_on(store.create()).unwrap();
        block_on(store.rename(note.id, "Café plans".into())).unwrap();
        block_on(store.set_favourite(note.id, true)).unwrap();
        for index in 0..60 {
            let other = block_on(store.create()).unwrap();
            block_on(store.rename(other.id, format!("Note {index}"))).unwrap();
        }
        let favourites = block_on(store.favourites()).unwrap();
        assert_eq!(favourites.len(), 1);
        assert_eq!(favourites[0].title, "Café plans");

        // "plans" matches the title from its 6th letter, after "é", which is 2 bytes.
        let search = store.search(SearchQuery {
            text: "plans".into(),
            order: SearchOrder::BestMatch,
            date: None,
            favourites_only: false,
        });
        let rows = block_on(search.next_batch()).unwrap();
        assert_eq!(rows[0].note.id, note.id);
        assert_eq!(rows[0].highlights, [TextRange { start: 6, end: 11 }]);

        // 61 notes come in a batch of 50, a batch of 11, then an empty batch.
        let all = store.search(SearchQuery {
            text: String::new(),
            order: SearchOrder::CreatedOldest,
            date: None,
            favourites_only: false,
        });
        let sizes: Vec<usize> = (0..3)
            .map(|_| block_on(all.next_batch()).unwrap().len())
            .collect();
        assert_eq!(sizes, [50, 11, 0]);

        drop(store);
        let _ = fs::remove_dir_all(folder);
    }
}
