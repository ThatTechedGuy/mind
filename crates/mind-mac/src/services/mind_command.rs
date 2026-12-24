//! What: This file is responsible for the path of the `mind` program, which the AI assistants start.
//! Why: Settings → Assistants shows the commands that add Mind to an assistant, and each of them has this
//! path.
//! How: the program is in Mind.app, thus its path comes from the path of the app that runs.

use std::{env, path::Path};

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
