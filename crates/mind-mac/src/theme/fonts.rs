//! What: This file is responsible for the font families of a theme. It also gives the fonts that
//! the user can select for the Typewriter Paper themes.
//! Why: a theme can change the fonts, not only the colours, such as a serif for the page text.
//! How: one struct of family names. Most themes use `SYSTEM_FONTS`, the paper themes
//! `PAPER_FONTS` or the fonts that the user selects from `FONT_CHOICES`.

/// The font families of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeFonts {
    /// The text of the app frame: the sidebar, menus, and settings.
    pub ui: &'static str,
    /// The text of a page.
    pub body: &'static str,
    /// The title and the headings of a page.
    pub heading: &'static str,
    /// Whether the sidebar uses the system font in place of `ui`.
    pub system_sidebar: bool,
}

impl ThemeFonts {
    /// The font of the sidebar.
    pub fn sidebar(&self) -> &'static str {
        if self.system_sidebar { SYSTEM } else { self.ui }
    }
}

/// The system font of macOS for all the text.
pub const SYSTEM_FONTS: ThemeFonts = ThemeFonts {
    ui: SYSTEM,
    body: SYSTEM,
    heading: SYSTEM,
    system_sidebar: false,
};

/// The fonts of a newspaper: a typewriter face for the app frame, a text serif for the page,
/// and a display serif for the titles. macOS has all three. The default of the Typewriter
/// Paper themes.
pub const PAPER_FONTS: ThemeFonts = ThemeFonts {
    ui: "American Typewriter",
    body: "Georgia",
    heading: "Baskerville",
    system_sidebar: false,
};

/// The fonts that the user can select for the Typewriter Paper themes: the system font, and
/// typewriter and serif fonts that each Mac has.
pub const FONT_CHOICES: [&str; 14] = [
    SYSTEM,
    "American Typewriter",
    "Courier New",
    "Baskerville",
    "Big Caslon",
    "Bodoni 72",
    "Charter",
    "Cochin",
    "Didot",
    "Georgia",
    "Hoefler Text",
    "Iowan Old Style",
    "Palatino",
    "Times New Roman",
];

/// Returns the font of `FONT_CHOICES` with this name, or `None` for a font that is not there.
pub fn font_choice(name: &str) -> Option<&'static str> {
    FONT_CHOICES.into_iter().find(|choice| *choice == name)
}

/// The name of a font for the user: "System" for the system font.
pub fn font_label(name: &str) -> &str {
    if name == SYSTEM { "System" } else { name }
}

/// The family name that GPUI gives the macOS system font.
const SYSTEM: &str = ".SystemUIFont";
