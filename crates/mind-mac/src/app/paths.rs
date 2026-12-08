//! What: the paths of the files that the app reads and writes.
//! Why: the app writes to the folders of the user, and each test gives its own temporary folder.
//! How: a struct of paths. `Paths::for_user` gives the folders that macOS uses for the data and
//! the logs of apps.

use std::{env, path::PathBuf};

/// The files that the app reads and writes. The tests give temporary paths.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The database of the notes.
    pub database: PathBuf,
    /// The preferences of the user, such as the theme.
    pub preferences: PathBuf,
    /// The log of the frame meter.
    #[cfg(feature = "frame-meter")]
    pub frame_log: PathBuf,
}

impl Paths {
    /// Returns the paths for the user who runs the app.
    pub fn for_user() -> Self {
        // `map_or_else` uses the temporary folder if `HOME` is not set.
        let home = env::var_os("HOME").map_or_else(env::temp_dir, PathBuf::from);
        Self {
            // macOS keeps the data of apps in this folder.
            database: home.join("Library/Application Support/Mind/mind.db"),
            preferences: home.join("Library/Application Support/Mind/preferences"),
            // macOS keeps the logs of apps in this folder.
            #[cfg(feature = "frame-meter")]
            frame_log: home.join("Library/Logs/Mind/frames.log"),
        }
    }
}
