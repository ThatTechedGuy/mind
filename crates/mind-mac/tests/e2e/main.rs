//! What: the end-to-end tests of the Mac app.
//! Why: each test does what the user does, thus a pass means that the feature works.
//! How: each test opens the full app in a window with no screen, sends real clicks and keys,
//! and examines the window and the files. All the tests are one program, thus it builds fast.

mod editor;
mod favourites;
// The app has the frame meter only in a build with the `frame-meter` feature.
#[cfg(feature = "frame-meter")]
mod frame_meter;
mod library_rows;
mod library_screen;
mod main_window;
mod rename;
mod rename_popover;
mod row_menu;
mod scroll_fades;
mod search_window;
mod settings;
mod side_peek;
mod sidebar;
mod support;
mod tabs;
