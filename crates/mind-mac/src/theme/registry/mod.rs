//! What: This file is responsible for all the themes of the app. It gives their names, appearances,
//! colours, fonts, and textures.
//! Why: a new theme must be only a new entry here, with no new code in the views.
//! How: each theme is a `static` `ThemeVariant`. `THEMES` lists them in the order of the
//! settings, and `find` gets one by the id that the preferences file keeps.

mod apps;
mod palettes;
mod styles;

pub use apps::*;
pub use palettes::*;
pub use styles::*;

use super::{fonts::ThemeFonts, palette::Palette, texture::Texture};

/// Whether a theme is light or dark. Mind uses a light theme in light mode, a dark theme in
/// dark mode, and in system mode the theme of the macOS appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    /// Dark text on a light background.
    Light,
    /// Light text on a dark background.
    Dark,
}

/// One theme.
#[derive(Debug, PartialEq)]
pub struct ThemeVariant {
    /// The id in the preferences file. Do not change the id of a released theme.
    pub id: &'static str,
    /// The name in the settings.
    pub name: &'static str,
    /// Light or dark.
    pub appearance: Appearance,
    /// The colours.
    pub palette: Palette,
    /// The font families.
    pub fonts: ThemeFonts,
    /// The texture over the backgrounds, or `None` for flat colours.
    pub texture: Option<Texture>,
}

/// All the themes, in the order of the settings.
pub static THEMES: [&ThemeVariant; 16] = [
    &MIND_LIGHT,
    &MIND_DARK,
    &NOTION_LIGHT,
    &NOTION_DARK,
    &GRUVBOX_LIGHT,
    &GRUVBOX_DARK,
    &AYU_LIGHT,
    &AYU_DARK,
    &AMP_LIGHT,
    &AMP_DARK,
    &TYPEWRITER_PAPER_LIGHT,
    &TYPEWRITER_PAPER_DARK,
    &PINK_LIGHT,
    &PINK_DARK,
    &RED_LIGHT,
    &RED_DARK,
];

/// Returns the theme with this id and appearance, or `None` when no theme has them, such as
/// after a theme was removed.
pub fn find(id: &str, appearance: Appearance) -> Option<&'static ThemeVariant> {
    THEMES
        .into_iter()
        .find(|theme| theme.id == id && theme.appearance == appearance)
}
