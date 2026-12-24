//! What: This file is responsible for the preferences of the user that stay after a restart. They
//! are the theme mode, the light and dark themes, the random theme, the background of the side
//! peek, the fonts of the Typewriter Paper themes, the zoom, and the open pages of the sidebar.
//! Why: the user sets them one time, not at each start.
//! How: a small text file of `key = value` lines, next to the database. The app reads it one
//! time at the start, and writes it again after each change. A missing or broken file, an
//! unknown key, an unknown theme, or an unknown font gives the default for that value. `settings` gives
//! the settings with their allowed values for the assistants, and `set` takes the new values of an
//! assistant.

use std::{collections::HashSet, fs, io, path::PathBuf};

use gpui_kit::{App, Global};
use mind_core::{PageId, Setting};

use crate::theme::{
    Appearance, FONT_CHOICES, THEMES, Theme, ThemeMode, ThemeSettings, ZOOM_LEVELS, find,
    font_choice,
};

/// The pages that are open in the sidebar. As in Notion, a page can be open in one section and
/// closed in the other.
#[derive(Default)]
pub struct OpenPages {
    /// The open pages in the rows of the favourites.
    pub favourites: HashSet<PageId>,
    /// The open pages in the tree under "Private".
    pub private: HashSet<PageId>,
}

/// The preferences file. A global, thus each window saves to the same file.
pub struct Preferences {
    path: PathBuf,
    open_pages: OpenPages,
}

impl Global for Preferences {}

impl Preferences {
    /// Reads the file at `path`, and returns the theme settings. It keeps the open pages, and the
    /// path for `save`.
    pub fn load(path: PathBuf, cx: &mut App) -> ThemeSettings {
        // No file is the first start: all the defaults.
        let (settings, open_pages) = fs::read_to_string(&path)
            .map(|text| parse(&text, ThemeSettings::default()))
            .unwrap_or_default();
        cx.set_global(Preferences { path, open_pages });
        settings
    }

    /// The pages that are open in the sidebar.
    pub fn open_pages(cx: &App) -> &OpenPages {
        &cx.global::<Preferences>().open_pages
    }

    /// The pages that are open in the sidebar, to change them. Call `save` after the change.
    pub fn open_pages_mut(cx: &mut App) -> &mut OpenPages {
        &mut cx.global_mut::<Preferences>().open_pages
    }

    /// Writes the settings of the global theme and the open pages to the file.
    pub fn save(cx: &App) {
        let Preferences { path, open_pages } = cx.global::<Preferences>();
        let text = format(Theme::global(cx).settings(), open_pages);
        // The file is small and changes only on a click, thus the write is on this thread. Then
        // two fast clicks cannot write in the wrong order.
        if let Err(error) = write(path, &text) {
            eprintln!("mind: the preferences were not saved: {error}");
        }
    }

    /// The settings of the global theme, with their allowed values.
    pub fn settings(cx: &App) -> Vec<Setting> {
        let values = values(Theme::global(cx).settings()).into_iter();
        let setting = |(name, value): (&str, String)| Setting {
            name: name.to_owned(),
            value,
            choices: choices(name),
        };
        values.map(setting).collect()
    }

    /// Applies the values of `settings`, and saves them.
    pub fn set(settings: &[Setting], cx: &mut App) {
        let lines = settings
            .iter()
            .map(|it| format!("{} = {}\n", it.name, it.value));
        let (settings, _) = parse(&lines.collect::<String>(), Theme::global(cx).settings());
        Theme::apply(settings, cx.window_appearance(), cx);
        Self::save(cx);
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

/// Reads the settings and the open pages from the lines of the file. A setting with no line keeps its
/// value in `settings`.
fn parse(text: &str, mut settings: ThemeSettings) -> (ThemeSettings, OpenPages) {
    let mut open_pages = OpenPages::default();
    for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
        let value = match value.trim() {
            // The Crimson themes became the Red themes.
            "crimson-light" => "red-light",
            "crimson-dark" => "red-dark",
            value => value,
        };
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
            "paper_ui_font" => font(value, &mut settings.paper_fonts.ui),
            "paper_body_font" => font(value, &mut settings.paper_fonts.body),
            "paper_heading_font" => font(value, &mut settings.paper_fonts.heading),
            "paper_system_sidebar" => settings.paper_fonts.system_sidebar = value == "true",
            // Only a zoom of `ZOOM_LEVELS`, thus a hand edit cannot break the layout.
            "zoom" => {
                if let Some(zoom) = value.parse().ok().filter(|zoom| ZOOM_LEVELS.contains(zoom)) {
                    settings.zoom = zoom;
                }
            }
            "open_pages" => open_pages.private = ids(value),
            "open_favourites" => open_pages.favourites = ids(value),
            _ => {}
        }
    }
    (settings, open_pages)
}

/// The ids in `value`, which commas separate. Text that is not an id is skipped.
fn ids(value: &str) -> HashSet<PageId> {
    value.split(',').filter_map(|id| id.parse().ok()).collect()
}

/// Puts the font with the name `value` in `slot`, or keeps the default for an unknown font.
fn font(value: &str, slot: &mut &'static str) {
    if let Some(choice) = font_choice(value) {
        *slot = choice;
    }
}

/// The name and the value of each setting, as the file has them.
fn values(settings: ThemeSettings) -> [(&'static str, String); 10] {
    let mode = match settings.mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    };
    let fonts = settings.paper_fonts;
    [
        ("theme_mode", mode.to_owned()),
        ("light_theme", settings.light.id.to_owned()),
        ("dark_theme", settings.dark.id.to_owned()),
        ("side_peek_tinted", settings.side_peek_tinted.to_string()),
        ("random_theme", settings.random.to_string()),
        ("paper_ui_font", fonts.ui.to_owned()),
        ("paper_body_font", fonts.body.to_owned()),
        ("paper_heading_font", fonts.heading.to_owned()),
        ("paper_system_sidebar", fonts.system_sidebar.to_string()),
        ("zoom", settings.zoom.to_string()),
    ]
}

/// The allowed values of the setting `name`.
fn choices(name: &str) -> Vec<String> {
    let themes = |appearance| {
        let themes = THEMES.iter().filter(move |it| it.appearance == appearance);
        themes.map(|theme| theme.id.to_owned()).collect()
    };
    match name {
        "theme_mode" => ["light", "dark", "system"].map(str::to_owned).into(),
        "light_theme" => themes(Appearance::Light),
        "dark_theme" => themes(Appearance::Dark),
        "zoom" => ZOOM_LEVELS.iter().map(f32::to_string).collect(),
        "paper_ui_font" | "paper_body_font" | "paper_heading_font" => {
            FONT_CHOICES.map(str::to_owned).into()
        }
        _ => ["true", "false"].map(str::to_owned).into(),
    }
}

/// Writes the settings and the open pages as the lines of the file.
fn format(settings: ThemeSettings, open_pages: &OpenPages) -> String {
    let ids = |pages: &HashSet<PageId>| {
        let ids: Vec<String> = pages.iter().map(PageId::to_string).collect();
        ids.join(",")
    };
    let pages = [
        ("open_pages", ids(&open_pages.private)),
        ("open_favourites", ids(&open_pages.favourites)),
    ];
    let lines = values(settings).into_iter().chain(pages);
    lines
        .map(|(name, value)| format!("{name} = {value}\n"))
        .collect()
}
