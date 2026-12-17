//! What: This file is responsible for the Mac app of Mind. The app draws the notes and sends the
//! commands of the user.
//! Why: a library, not only a program, lets the end-to-end tests open the real window.
//! How: one folder for each kind of code. `app` starts the app and opens its windows. `theme`
//! holds the colours and sizes. `containers` hold state and call the services: the window and
//! its parts. `components` draw only what they get, as props. `services` do the work that is
//! not drawing: the shared list of notes, the alerts, and the preferences.

// The GPUI derive macros write `gpui::` paths. This alias gives that name to GPUI Kit.
extern crate gpui_kit as gpui;

pub mod app;
pub mod components;
pub mod containers;
pub mod services;
pub mod theme;
