//! What: This file is responsible for the rules of the back and forward arrows. They keep the places
//! that one tab showed, and tell which place an arrow shows.
//! Why: the PRD wants back and forward on the Mac and on the iPhone, and an arrow must do the same
//! in each app. The rules have no UI and no SQL, thus the two apps can use them.
//! How: as in a browser, a history has the place that shows now, the places before it, and the places
//! after it. A step moves the place that shows to the other side. A visit to a new place removes the
//! places after it. The history keeps ids and not titles, thus a rename changes nothing here.
//!
//! The same place never comes two times in a row, also after pages go to the Trash. Thus each step
//! shows another place. A history has no limit: a visit is a click of the user and costs a few bytes.
//! No step and no visit goes over the list. Only `remove` does, and it finds each page in a set.

use std::collections::HashSet;

use crate::PageId;

/// A place that a tab can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visit {
    /// The list of all the pages.
    Library,
    /// A page.
    Page(PageId),
}

/// The direction of a step in a history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryStep {
    /// To the place that the tab showed before.
    Back,
    /// To the place that the last step back left.
    Forward,
}

/// The places that one tab showed. A new tab has an empty history.
#[derive(Debug, Clone, Default)]
pub struct TabHistory {
    /// The places before the place that shows. The nearest one is the last.
    back: Vec<Visit>,
    /// The place that shows, or `None` in an empty tab.
    now: Option<Visit>,
    /// The places after the place that shows. The nearest one is the last.
    forward: Vec<Visit>,
}

impl TabHistory {
    /// The place that shows, or `None` in an empty tab.
    pub fn now(&self) -> Option<Visit> {
        self.now
    }

    /// Whether `step` has a place to go to.
    pub fn can_go(&self, step: HistoryStep) -> bool {
        match step {
            HistoryStep::Back => !self.back.is_empty(),
            HistoryStep::Forward => !self.forward.is_empty(),
        }
    }

    /// Adds a place that the user opened. The places after the old place go away. A visit to the
    /// place that shows changes nothing.
    pub fn visit(&mut self, place: Visit) {
        if self.now == Some(place) {
            return;
        }
        self.back.extend(self.now.replace(place));
        self.forward.clear();
    }

    /// Goes one step, and returns the place that shows now. It returns `None` and changes nothing
    /// when there is no place in that direction.
    pub fn go(&mut self, step: HistoryStep) -> Option<Visit> {
        let (from, to) = match step {
            HistoryStep::Back => (&mut self.back, &mut self.forward),
            HistoryStep::Forward => (&mut self.forward, &mut self.back),
        };
        let place = from.pop()?;
        to.extend(self.now.replace(place));
        Some(place)
    }

    /// Takes the pages `gone` out of the places before and after the place that shows. The place
    /// that shows stays, because the app closes a tab when its page goes to the Trash.
    pub fn remove(&mut self, gone: &HashSet<PageId>) {
        for places in [&mut self.back, &mut self.forward] {
            places.retain(|place| !matches!(place, Visit::Page(id) if gone.contains(id)));
            // The places at the two sides of a removed page can be the same place.
            places.dedup();
            if places.last().copied() == self.now {
                places.pop();
            }
        }
    }
}
