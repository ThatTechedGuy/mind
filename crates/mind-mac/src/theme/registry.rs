//! What: all the themes of the app: their names, appearances, colours, fonts, and textures.
//! Why: a new theme must be only a new entry here, with no new code in the views.
//! How: each theme is a `static` `ThemeVariant`. `THEMES` lists them in the order of the
//! settings, and `find` gets one by the id that the preferences file keeps.

use super::{
    fonts::{PAPER_FONTS, SYSTEM_FONTS, ThemeFonts},
    palette::{PRESSED_ALPHA, Palette, hex, rgba},
    texture::Texture,
};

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
    &CRIMSON_LIGHT,
    &CRIMSON_DARK,
];

/// Returns the theme with this id and appearance, or `None` when no theme has them, such as
/// after a theme was removed.
pub fn find(id: &str, appearance: Appearance) -> Option<&'static ThemeVariant> {
    THEMES
        .into_iter()
        .find(|theme| theme.id == id && theme.appearance == appearance)
}

/// The light theme of Mind: warm paper and the gold of the Mind icon. The default light theme.
pub static MIND_LIGHT: ThemeVariant = ThemeVariant {
    id: "mind-light",
    name: "Mind Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFFFDF8),
        bg_chrome: hex(0xFAF6EC),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(28, 34, 43, 0.05),
        bg_pressed: rgba(28, 34, 43, 0.05 + PRESSED_ALPHA),
        sidebar_selected: rgba(28, 34, 43, 0.04),
        text_selection: rgba(244, 172, 58, 0.3),
        modal_backdrop: rgba(11, 14, 19, 0.5),
        content_primary: hex(0x1C222B),
        content_secondary: hex(0x6B6F76),
        content_tertiary: rgba(28, 34, 43, 0.4),
        divider: rgba(28, 34, 43, 0.09),
        border_primary: hex(0xE9E3D4),
        accent: hex(0xC47A1E),
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0xA8661A),
        accent_pressed: hex(0x8A5212),
        focus_ring: hex(0xF4AC3A),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The dark theme of Mind: the slate plate and the gold of the Mind icon. The default dark
/// theme.
pub static MIND_DARK: ThemeVariant = ThemeVariant {
    id: "mind-dark",
    name: "Mind Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x0F1318),
        bg_chrome: hex(0x161B22),
        bg_elevated: hex(0x1C222B),
        bg_hover: rgba(255, 237, 184, 0.06),
        bg_pressed: rgba(255, 237, 184, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(255, 237, 184, 0.05),
        text_selection: rgba(244, 172, 58, 0.3),
        modal_backdrop: rgba(5, 7, 10, 0.8),
        content_primary: hex(0xEEEAE0),
        content_secondary: hex(0xA6A9AE),
        content_tertiary: hex(0x6E747D),
        divider: rgba(255, 237, 184, 0.08),
        border_primary: hex(0x2A313B),
        accent: hex(0xF4AC3A),
        on_accent: hex(0x0B0E13),
        accent_hover: hex(0xFFD45E),
        accent_pressed: hex(0xC47A1E),
        focus_ring: hex(0xFFD45E),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The light theme of the Notion app.
pub static NOTION_LIGHT: ThemeVariant = ThemeVariant {
    id: "notion-light",
    name: "Notion Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFFFFFF),
        bg_chrome: hex(0xFBFBFA),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(33, 27, 23, 0.05),
        bg_pressed: rgba(33, 27, 23, 0.05 + PRESSED_ALPHA),
        sidebar_selected: rgba(0, 0, 0, 0.03),
        text_selection: rgba(35, 131, 226, 0.28),
        modal_backdrop: rgba(15, 15, 15, 0.6),
        content_primary: hex(0x2C2C2B),
        content_secondary: hex(0x7D7A75),
        content_tertiary: rgba(55, 53, 47, 0.4),
        divider: rgba(55, 53, 47, 0.09),
        border_primary: hex(0xE6E5E3),
        accent: NOTION_BLUE,
        on_accent: hex(0xFFFFFF),
        accent_hover: NOTION_BLUE_HOVER,
        accent_pressed: NOTION_BLUE_PRESSED,
        focus_ring: NOTION_FOCUS_RING,
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The dark theme of the Notion app. The sidebar is a little lighter than the page, thus the
/// user sees where it ends.
pub static NOTION_DARK: ThemeVariant = ThemeVariant {
    id: "notion-dark",
    name: "Notion Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x191919),
        bg_chrome: hex(0x202020),
        bg_elevated: hex(0x252525),
        bg_hover: rgba(255, 255, 255, 0.055),
        bg_pressed: rgba(255, 255, 255, 0.055 + PRESSED_ALPHA),
        sidebar_selected: rgba(255, 255, 255, 0.05),
        text_selection: rgba(35, 131, 226, 0.4),
        modal_backdrop: rgba(15, 15, 15, 0.8),
        content_primary: hex(0xF0EFED),
        content_secondary: hex(0xADA9A3),
        content_tertiary: hex(0x7D7A75),
        divider: rgba(255, 255, 255, 0.094),
        border_primary: hex(0x383836),
        accent: NOTION_BLUE,
        on_accent: hex(0xFFFFFF),
        accent_hover: NOTION_BLUE_HOVER,
        accent_pressed: NOTION_BLUE_PRESSED,
        focus_ring: NOTION_FOCUS_RING,
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The light Gruvbox palette, with its orange as the accent.
pub static GRUVBOX_LIGHT: ThemeVariant = ThemeVariant {
    id: "gruvbox-light",
    name: "Gruvbox Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFBF1C7),
        bg_chrome: hex(0xF2E5BC),
        bg_elevated: hex(0xF9F5D7),
        bg_hover: rgba(60, 56, 54, 0.06),
        bg_pressed: rgba(60, 56, 54, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(60, 56, 54, 0.05),
        text_selection: rgba(7, 102, 120, 0.2),
        modal_backdrop: rgba(40, 40, 40, 0.5),
        content_primary: hex(0x3C3836),
        content_secondary: hex(0x665C54),
        content_tertiary: hex(0x928374),
        divider: rgba(60, 56, 54, 0.12),
        border_primary: hex(0xD5C4A1),
        accent: hex(0xD65D0E),
        on_accent: hex(0xFBF1C7),
        accent_hover: hex(0xC14F09),
        accent_pressed: hex(0xAF3A03),
        focus_ring: hex(0xD65D0E),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The dark Gruvbox palette, with its orange as the accent.
pub static GRUVBOX_DARK: ThemeVariant = ThemeVariant {
    id: "gruvbox-dark",
    name: "Gruvbox Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x282828),
        bg_chrome: hex(0x32302F),
        bg_elevated: hex(0x3C3836),
        bg_hover: rgba(235, 219, 178, 0.06),
        bg_pressed: rgba(235, 219, 178, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(235, 219, 178, 0.05),
        text_selection: rgba(131, 165, 152, 0.3),
        modal_backdrop: rgba(29, 32, 33, 0.8),
        content_primary: hex(0xEBDBB2),
        content_secondary: hex(0xBDAE93),
        content_tertiary: hex(0x928374),
        divider: rgba(235, 219, 178, 0.1),
        border_primary: hex(0x504945),
        accent: hex(0xFE8019),
        on_accent: hex(0x282828),
        accent_hover: hex(0xFE9A45),
        accent_pressed: hex(0xD65D0E),
        focus_ring: hex(0xFE8019),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The light Ayu palette.
pub static AYU_LIGHT: ThemeVariant = ThemeVariant {
    id: "ayu-light",
    name: "Ayu Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFCFCFC),
        bg_chrome: hex(0xF8F9FA),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(92, 97, 102, 0.06),
        bg_pressed: rgba(92, 97, 102, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(92, 97, 102, 0.05),
        text_selection: rgba(3, 91, 214, 0.15),
        modal_backdrop: rgba(0, 0, 0, 0.4),
        content_primary: hex(0x5C6166),
        content_secondary: hex(0x8A9199),
        content_tertiary: rgba(138, 145, 153, 0.6),
        divider: rgba(107, 125, 143, 0.12),
        border_primary: hex(0xE7EAED),
        accent: hex(0xFFAA33),
        on_accent: hex(0x1F2430),
        accent_hover: hex(0xF29718),
        accent_pressed: hex(0xE08A0B),
        focus_ring: hex(0xFFAA33),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The dark Ayu palette.
pub static AYU_DARK: ThemeVariant = ThemeVariant {
    id: "ayu-dark",
    name: "Ayu Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x0D1017),
        bg_chrome: hex(0x0B0E14),
        bg_elevated: hex(0x141821),
        bg_hover: rgba(191, 189, 182, 0.06),
        bg_pressed: rgba(191, 189, 182, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(191, 189, 182, 0.05),
        text_selection: rgba(64, 159, 255, 0.3),
        modal_backdrop: rgba(1, 6, 14, 0.8),
        content_primary: hex(0xBFBDB6),
        content_secondary: hex(0x8B9099),
        content_tertiary: hex(0x565B66),
        divider: rgba(191, 189, 182, 0.08),
        border_primary: hex(0x262B35),
        accent: hex(0xE6B450),
        on_accent: hex(0x0D1017),
        accent_hover: hex(0xFFC966),
        accent_pressed: hex(0xC99A3C),
        focus_ring: hex(0xE6B450),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The light theme of the Amp app: the colours of its web and desktop app, with its green
/// theme accent.
pub static AMP_LIGHT: ThemeVariant = ThemeVariant {
    id: "amp-light",
    name: "Amp Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFAFAF8),
        bg_chrome: hex(0xEEF0EA),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(11, 13, 11, 0.07),
        bg_pressed: rgba(11, 13, 11, 0.07 + PRESSED_ALPHA),
        sidebar_selected: rgba(11, 13, 11, 0.05),
        text_selection: rgba(40, 107, 189, 0.25),
        modal_backdrop: rgba(11, 13, 11, 0.45),
        content_primary: hex(0x0B0D0B),
        content_secondary: hex(0x595959),
        content_tertiary: rgba(11, 13, 11, 0.4),
        divider: rgba(135, 139, 134, 0.2),
        border_primary: hex(0xDCDED8),
        accent: hex(0x4F8457),
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0x43744A),
        accent_pressed: hex(0x38633E),
        focus_ring: hex(0x0B0D0B),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// The dark theme of the Amp app: the colours of its web and desktop app, with its green
/// theme accent.
pub static AMP_DARK: ThemeVariant = ThemeVariant {
    id: "amp-dark",
    name: "Amp Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x0B0D0B),
        bg_chrome: hex(0x121413),
        bg_elevated: hex(0x151815),
        bg_hover: rgba(246, 255, 245, 0.07),
        bg_pressed: rgba(246, 255, 245, 0.07 + PRESSED_ALPHA),
        sidebar_selected: rgba(246, 255, 245, 0.05),
        text_selection: rgba(108, 160, 224, 0.35),
        modal_backdrop: rgba(0, 0, 0, 0.7),
        content_primary: hex(0xF6FFF5),
        content_secondary: hex(0x9CA49C),
        content_tertiary: hex(0x6B726B),
        divider: rgba(135, 139, 134, 0.2),
        border_primary: hex(0x2A2D2A),
        accent: hex(0x97CC9A),
        on_accent: hex(0x0B0D0B),
        accent_hover: hex(0xACD9AE),
        accent_pressed: hex(0x82B985),
        focus_ring: hex(0xF6FFF5),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// A newspaper: black ink on warm newsprint with a paper grain, and serif text. The accent is
/// the red of a typewriter ribbon, and selected text has the yellow of a highlighter pen.
pub static TYPEWRITER_PAPER_LIGHT: ThemeVariant = ThemeVariant {
    id: "typewriter-paper-light",
    name: "Typewriter Paper Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xF3EEE2),
        bg_chrome: hex(0xEAE3D3),
        bg_elevated: hex(0xF8F4EA),
        bg_hover: rgba(43, 36, 26, 0.06),
        bg_pressed: rgba(43, 36, 26, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(43, 36, 26, 0.05),
        text_selection: rgba(232, 196, 64, 0.42),
        modal_backdrop: rgba(28, 24, 18, 0.55),
        content_primary: hex(0x1F1B16),
        content_secondary: hex(0x5F574B),
        content_tertiary: rgba(43, 36, 26, 0.45),
        divider: rgba(43, 36, 26, 0.16),
        border_primary: hex(0xD3CAB6),
        accent: RIBBON_RED,
        on_accent: hex(0xFFFFFF),
        accent_hover: RIBBON_RED_HOVER,
        accent_pressed: RIBBON_RED_PRESSED,
        focus_ring: RIBBON_RED,
    },
    fonts: PAPER_FONTS,
    texture: Some(Texture::PaperGrain),
};

/// A newspaper at night: pale ink on carbon paper with the same grain, serif text, and red.
pub static TYPEWRITER_PAPER_DARK: ThemeVariant = ThemeVariant {
    id: "typewriter-paper-dark",
    name: "Typewriter Paper Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x1D1B17),
        bg_chrome: hex(0x24211C),
        bg_elevated: hex(0x2B2822),
        bg_hover: rgba(236, 228, 210, 0.06),
        bg_pressed: rgba(236, 228, 210, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(236, 228, 210, 0.05),
        text_selection: rgba(214, 170, 60, 0.35),
        modal_backdrop: rgba(8, 7, 5, 0.75),
        content_primary: hex(0xE9E2D2),
        content_secondary: hex(0xA9A08F),
        content_tertiary: hex(0x7A7264),
        divider: rgba(236, 228, 210, 0.12),
        border_primary: hex(0x3E3930),
        accent: RIBBON_RED,
        on_accent: hex(0xFFFFFF),
        accent_hover: RIBBON_RED_HOVER,
        accent_pressed: RIBBON_RED_PRESSED,
        focus_ring: RIBBON_RED,
    },
    fonts: PAPER_FONTS,
    texture: Some(Texture::PaperGrain),
};

/// Bubblegum: soft blush paper, plum text, and a bright pink accent.
pub static PINK_LIGHT: ThemeVariant = ThemeVariant {
    id: "pink-light",
    name: "Pink Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFFF7FB),
        bg_chrome: hex(0xFFEEF6),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(190, 24, 93, 0.06),
        bg_pressed: rgba(190, 24, 93, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(190, 24, 93, 0.05),
        text_selection: rgba(236, 72, 153, 0.22),
        modal_backdrop: rgba(61, 34, 48, 0.45),
        content_primary: hex(0x3D2230),
        content_secondary: hex(0x8A6476),
        content_tertiary: rgba(61, 34, 48, 0.4),
        divider: rgba(190, 24, 93, 0.1),
        border_primary: hex(0xF7D6E6),
        accent: hex(0xEC4899),
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0xDB2777),
        accent_pressed: hex(0xBE185D),
        focus_ring: hex(0xF472B6),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// Bubblegum at night: deep plum, pale pink text, and a candy pink accent.
pub static PINK_DARK: ThemeVariant = ThemeVariant {
    id: "pink-dark",
    name: "Pink Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x1E1219),
        bg_chrome: hex(0x26161F),
        bg_elevated: hex(0x2E1B26),
        bg_hover: rgba(251, 231, 241, 0.06),
        bg_pressed: rgba(251, 231, 241, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(251, 231, 241, 0.05),
        text_selection: rgba(244, 114, 182, 0.3),
        modal_backdrop: rgba(10, 4, 8, 0.75),
        content_primary: hex(0xFBE7F1),
        content_secondary: hex(0xC9A3B6),
        content_tertiary: hex(0x8C6A7B),
        divider: rgba(251, 231, 241, 0.09),
        border_primary: hex(0x3E2633),
        accent: hex(0xF9A8D4),
        on_accent: hex(0x3D0F26),
        accent_hover: hex(0xFBC4E1),
        accent_pressed: hex(0xF472B6),
        focus_ring: hex(0xF9A8D4),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// Neutral greys with one strong red, #DA1710, as the accent.
pub static CRIMSON_LIGHT: ThemeVariant = ThemeVariant {
    id: "crimson-light",
    name: "Crimson Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFFFFFF),
        bg_chrome: hex(0xFAF8F8),
        bg_elevated: hex(0xFFFFFF),
        bg_hover: rgba(31, 26, 26, 0.05),
        bg_pressed: rgba(31, 26, 26, 0.05 + PRESSED_ALPHA),
        sidebar_selected: rgba(31, 26, 26, 0.04),
        text_selection: rgba(218, 23, 16, 0.18),
        modal_backdrop: rgba(20, 12, 12, 0.5),
        content_primary: hex(0x1F1A1A),
        content_secondary: hex(0x6E6464),
        content_tertiary: rgba(31, 26, 26, 0.4),
        divider: rgba(31, 26, 26, 0.09),
        border_primary: hex(0xE8E2E2),
        accent: CRIMSON,
        on_accent: hex(0xFFFFFF),
        accent_hover: CRIMSON_HOVER,
        accent_pressed: CRIMSON_PRESSED,
        focus_ring: CRIMSON,
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// Warm near-black with the same strong red as the accent.
pub static CRIMSON_DARK: ThemeVariant = ThemeVariant {
    id: "crimson-dark",
    name: "Crimson Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x161212),
        bg_chrome: hex(0x1D1717),
        bg_elevated: hex(0x241D1D),
        bg_hover: rgba(244, 236, 235, 0.06),
        bg_pressed: rgba(244, 236, 235, 0.06 + PRESSED_ALPHA),
        sidebar_selected: rgba(244, 236, 235, 0.05),
        text_selection: rgba(218, 23, 16, 0.35),
        modal_backdrop: rgba(6, 3, 3, 0.8),
        content_primary: hex(0xF4ECEB),
        content_secondary: hex(0xB3A6A5),
        content_tertiary: hex(0x7D7170),
        divider: rgba(244, 236, 235, 0.09),
        border_primary: hex(0x3A2E2E),
        accent: CRIMSON,
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0xE8352E),
        accent_pressed: CRIMSON_PRESSED,
        focus_ring: CRIMSON,
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

// The red of both Crimson themes: the brand red of Westpac, RGB 218 23 16.
const CRIMSON: gpui_kit::Rgba = hex(0xDA1710);
const CRIMSON_HOVER: gpui_kit::Rgba = hex(0xC01410);
const CRIMSON_PRESSED: gpui_kit::Rgba = hex(0x990000);

// The blue of Notion, the same in both Notion themes.
const NOTION_BLUE: gpui_kit::Rgba = hex(0x2383E2);
const NOTION_BLUE_HOVER: gpui_kit::Rgba = hex(0x0077D4);
const NOTION_BLUE_PRESSED: gpui_kit::Rgba = hex(0x006BC7);
const NOTION_FOCUS_RING: gpui_kit::Rgba = hex(0x2783DE);

// The red of a typewriter ribbon, the same in both Typewriter Paper themes.
const RIBBON_RED: gpui_kit::Rgba = hex(0xA8382C);
const RIBBON_RED_HOVER: gpui_kit::Rgba = hex(0x962F24);
const RIBBON_RED_PRESSED: gpui_kit::Rgba = hex(0x82281E);
