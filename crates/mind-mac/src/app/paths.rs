//! What: This file is responsible for the paths of the files that the app reads and writes.
//! Why: the app writes to the folders of the user, and each test gives its own temporary folder.
//! How: a struct of paths. `Paths::for_user` gives the folders that macOS uses for the data and
//! the logs of apps. `mind_command` gives the path of the program for the AI assistants.

use std::{
    env,
    path::{Path, PathBuf},
};

/// The files that the app reads and writes. The tests give temporary paths.
#[derive(Debug, Clone)]
pub struct Paths {
    /// The database of the notes.
    pub database: PathBuf,
    /// The preferences of the user, such as the theme.
    pub preferences: PathBuf,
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
        }
    }
}

/// The path of the `mind` program, as Terminal takes it. The release puts it in the folder `Helpers` of
/// Mind.app: next to the app, `mind` and `Mind` would be one file. In a build from `cargo`, it is next to
/// the app.
pub fn mind_command() -> String {
    let app = env::current_exe().unwrap_or_default();
    let folder = app.parent().map(Path::to_owned).unwrap_or_default();
    let helper = folder.with_file_name("Helpers").join("mind");
    let command = if helper.exists() {
        helper
    } else {
        folder.join("mind")
    };
    let command = command.display().to_string();
    match command.contains(|c: char| !c.is_ascii_alphanumeric() && !"/._-".contains(c)) {
        true => format!("'{}'", command.replace('\'', r"'\''")),
        false => command,
    }
}
