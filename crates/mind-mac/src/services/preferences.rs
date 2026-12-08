//! What: the preferences of the user that stay after a restart: the theme mode, the light and
//! dark themes, the random theme, and the background of the side peek.
//! Why: the user sets them one time, not at each start.
//! How: a small text file of `key = value` lines, next to the database. The app reads it one
//! time at the start, and writes it again after each change. A missing or broken file, an
//! unknown key, or an unknown theme gives the default for that value.

use std::{fs, io, path::PathBuf};

use gpui_kit::{App, Global};

use crate::theme::{Appearance, Theme, ThemeMode, ThemeSettings, find};

/// The preferences file. A global, thus each window saves to the same file.
pub struct Preferences {
    path: PathBuf,
}

impl Global for Preferences {}

impl Preferences {
    /// Reads the theme settings from the file at `path`, and keeps the path for `save`.
    pub fn load(path: PathBuf, cx: &mut App) -> ThemeSettings {
        // No file is the first start: all the defaults.
        let settings = fs::read_to_string(&path)
            .map(|text| parse(&text))
            .unwrap_or_default();
        cx.set_global(Preferences { path });
        settings
    }

    /// Writes the settings of the global theme to the file.
    pub fn save(cx: &App) {
        let path = &cx.global::<Preferences>().path;
        let text = format(Theme::global(cx).settings());
        // The file is less than 100 bytes and changes only on a click in the settings, thus
        // the write is on this thread. Then two fast clicks cannot write in the wrong order.
        if let Err(error) = write(path, &text) {
            eprintln!("mind: the preferences were not saved: {error}");
        }
    }
}

/// Writes `text` to a temporary file and renames it to `path`. A rename replaces the file in
/// one step, thus a crash during the write cannot leave half a file.
fn write(path: &PathBuf, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(temporary, path)
}

/// Reads the settings from the lines of the file.
fn parse(text: &str) -> ThemeSettings {
    let mut settings = ThemeSettings::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        let value = value.trim();
        match key.trim() {
            "theme_mode" => {
                settings.mode = match value {
                    "light" => ThemeMode::Light,
                    "dark" => ThemeMode::Dark,
                    _ => ThemeMode::System,
                };
            }
            "light_theme" => {
                settings.light = find(value, Appearance::Light).unwrap_or(settings.light);
            }
            "dark_theme" => {
                settings.dark = find(value, Appearance::Dark).unwrap_or(settings.dark);
            }
            "side_peek_tinted" => settings.side_peek_tinted = value != "false",
            "random_theme" => settings.random = value == "true",
            _ => {}
        }
    }
    settings
}

/// Writes the settings as the lines of the file.
fn format(settings: ThemeSettings) -> String {
    let mode = match settings.mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    };
    format!(
        "theme_mode = {mode}\nlight_theme = {}\ndark_theme = {}\nside_peek_tinted = {}\n\
         random_theme = {}\n",
        settings.light.id, settings.dark.id, settings.side_peek_tinted, settings.random
    )
}
