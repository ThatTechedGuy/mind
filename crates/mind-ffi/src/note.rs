//! What: This file is responsible for the records of one note: the note as a list shows it, the
//! facts of its menu, and a saved picture.
//! Why: the store, the search, and the library all give notes to Swift in one form.
//! How: plain records with public fields, made from the types of `mind-core`.

use boltffi::*;
use mind_core::Page;
use uuid::Uuid;

/// A note as a list shows it.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// The id of the note. It does not change.
    pub id: Uuid,
    /// The title. Empty means "Untitled".
    pub title: String,
    /// Whether the note is a favourite.
    pub favourite: bool,
    /// The icon, such as an emoji, or `nil` for the page icon.
    pub icon: Option<String>,
    /// Whether the note is a database. The notes inside it are its rows.
    pub database: bool,
}

impl From<&Page> for Note {
    fn from(page: &Page) -> Self {
        Self {
            id: page.id().into(),
            title: page.title().to_owned(),
            favourite: page.favourite().is_some(),
            icon: page.icon().map(str::to_owned),
            database: page.is_database(),
        }
    }
}

/// The facts that the menu of a note shows.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct NoteStats {
    /// The date and the time of the last change.
    pub edited: String,
    /// The count of the words of the text.
    pub words: u64,
    /// The count of the characters of the text.
    pub characters: u64,
}

/// A picture that the database has.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    /// The id of the file.
    pub asset: Uuid,
    /// The width of the picture, in pixels.
    pub width: u32,
    /// The height of the picture, in pixels.
    pub height: u32,
}
