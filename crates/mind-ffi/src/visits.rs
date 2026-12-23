//! What: This file is responsible for Back and Forward in the iPhone app.
//! Why: the arrows of the iPhone app must follow the same rules as the arrows of a Mac tab.
//! How: `Visits` holds one `TabHistory` of `mind-core`, because the iPhone app shows one page at a
//! time. `Place` is a place that it can show.

use std::sync::Mutex;

use boltffi::*;
use mind_core::{HistoryStep, TabHistory, Visit};
use uuid::Uuid;

use crate::lock;

/// A place that the app can show.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The list of all the notes.
    Library,
    /// A note.
    Page {
        /// The id of the note.
        id: Uuid,
    },
}

impl From<Visit> for Place {
    fn from(visit: Visit) -> Self {
        match visit {
            Visit::Library => Self::Library,
            Visit::Page(id) => Self::Page { id: id.into() },
        }
    }
}

/// The places that the app showed.
#[export]
#[derive(Default)]
pub struct Visits(Mutex<TabHistory>);

/// The step back, or forward for `forward`.
fn step(forward: bool) -> HistoryStep {
    match forward {
        true => HistoryStep::Forward,
        false => HistoryStep::Back,
    }
}

#[export]
impl Visits {
    /// An empty history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a place that the user opened.
    pub fn visit(&self, place: Place) {
        lock(&self.0).visit(match place {
            Place::Library => Visit::Library,
            Place::Page { id } => Visit::Page(id.into()),
        });
    }

    /// Whether a step back, or forward for `forward`, has a place to go to.
    pub fn can_go(&self, forward: bool) -> bool {
        lock(&self.0).can_go(step(forward))
    }

    /// Goes one step back, or forward for `forward`, and returns the place that shows now.
    pub fn go(&self, forward: bool) -> Option<Place> {
        lock(&self.0).go(step(forward)).map(Place::from)
    }

    /// Takes the notes `gone`, which went to the Trash, out of the history.
    pub fn remove(&self, gone: Vec<Uuid>) {
        lock(&self.0).remove(&gone.into_iter().map(Into::into).collect());
    }
}
