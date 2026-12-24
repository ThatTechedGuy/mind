//! What: This file is responsible for the services of the Mac app. A service is work that is not
//! drawing.
//! Why: the containers share this work, and it stays out of the views.
//! How: `library` is the list of notes that all the windows share, `note` is one open note, and
//! `database` is one open database. `pictures` adds pictures and keeps their bytes. `web_views` makes
//! the web views of the pages of the artifacts. `alert` tells the user about a change that was not
//! saved. `preferences` keeps the settings of the user in a file. `mind_command` finds the program for the
//! AI assistants. `sync` keeps the sync of this Mac running, and `keychain` keeps its setup code.

pub mod alert;
pub mod database;
pub mod keychain;
pub mod library;
pub mod mind_command;
pub mod note;
pub mod pictures;
pub mod preferences;
pub mod sync;
pub mod web_views;
