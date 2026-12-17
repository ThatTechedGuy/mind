//! What: This file is responsible for the services of the Mac app. A service is work that is not
//! drawing.
//! Why: the containers share this work, and it stays out of the views.
//! How: `library` is the list of notes that all the windows share, and `note` is one open note.
//! `alert` tells the user about a change that was not saved. `preferences` keeps the settings
//! of the user in a file.

pub mod alert;
pub mod library;
pub mod note;
pub mod preferences;
