//! What: the font families of a theme.
//! Why: a theme can change the fonts, not only the colours, such as a serif for the page text.
//! How: one struct of family names. Most themes use `SYSTEM_FONTS`, the paper themes
//! `PAPER_FONTS`.

/// The font families of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeFonts {
    /// The text of the app frame: the sidebar, menus, and settings.
    pub ui: &'static str,
    /// The text of a page.
    pub body: &'static str,
    /// The title and the headings of a page.
    pub heading: &'static str,
}

/// The system font of macOS for all the text.
pub const SYSTEM_FONTS: ThemeFonts = ThemeFonts {
    ui: ".SystemUIFont",
    body: ".SystemUIFont",
    heading: ".SystemUIFont",
};

/// The fonts of a newspaper: a typewriter face for the app frame, a text serif for the page,
/// and a display serif for the titles. macOS has all three.
pub const PAPER_FONTS: ThemeFonts = ThemeFonts {
    ui: "American Typewriter",
    body: "Georgia",
    heading: "Baskerville",
};
