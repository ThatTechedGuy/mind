//! What: the services of the Mac app: work that is not drawing.
//! Why: the containers share this work, and it stays out of the views.
//! How: `library` is the list of notes that all the windows share. `preferences` keeps the
//! settings of the user in a file. `frame_recorder` reads the frame times for the frame meter.

#[cfg(feature = "frame-meter")]
pub mod frame_recorder;
pub mod library;
pub mod preferences;
