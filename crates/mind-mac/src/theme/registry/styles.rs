//! What: This file is responsible for the themes with their own style: Typewriter Paper, Pink, and
//! Red.
//! Why: these themes change the fonts or the texture, or colour all of the app.
//! How: one `static` `ThemeVariant` for each theme, which `THEMES` lists.

use crate::theme::{
    fonts::{PAPER_FONTS, SYSTEM_FONTS},
    palette::{PRESSED_ALPHA, Palette, hex, rgba},
    texture::Texture,
};

use super::{Appearance, ThemeVariant};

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

/// Red throughout: rose paper, a pink-red sidebar, dark red text, and the strong red
/// #DA1710 as the accent.
pub static RED_LIGHT: ThemeVariant = ThemeVariant {
    id: "red-light",
    name: "Red Light",
    appearance: Appearance::Light,
    palette: Palette {
        bg_base: hex(0xFFF4F3),
        bg_chrome: hex(0xFDE3E0),
        bg_elevated: hex(0xFFFAFA),
        bg_hover: rgba(218, 23, 16, 0.07),
        bg_pressed: rgba(218, 23, 16, 0.07 + PRESSED_ALPHA),
        sidebar_selected: rgba(218, 23, 16, 0.08),
        text_selection: rgba(218, 23, 16, 0.2),
        modal_backdrop: rgba(60, 8, 6, 0.5),
        content_primary: hex(0x3B0B09),
        content_secondary: hex(0x8C3F3A),
        content_tertiary: rgba(59, 11, 9, 0.42),
        divider: rgba(218, 23, 16, 0.14),
        border_primary: hex(0xF5C6C1),
        accent: RED,
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0xC01410),
        accent_pressed: hex(0x990000),
        focus_ring: RED,
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

/// Red throughout at night: deep oxblood, a darker red sidebar, rose text, and the strong red
/// as the accent.
pub static RED_DARK: ThemeVariant = ThemeVariant {
    id: "red-dark",
    name: "Red Dark",
    appearance: Appearance::Dark,
    palette: Palette {
        bg_base: hex(0x240A09),
        bg_chrome: hex(0x2F0D0B),
        bg_elevated: hex(0x3A110E),
        bg_hover: rgba(255, 214, 210, 0.07),
        bg_pressed: rgba(255, 214, 210, 0.07 + PRESSED_ALPHA),
        sidebar_selected: rgba(255, 214, 210, 0.06),
        text_selection: rgba(218, 23, 16, 0.4),
        modal_backdrop: rgba(10, 2, 2, 0.8),
        content_primary: hex(0xFDE9E7),
        content_secondary: hex(0xDDA29C),
        content_tertiary: hex(0xA0625C),
        divider: rgba(255, 214, 210, 0.1),
        border_primary: hex(0x55201B),
        accent: RED,
        on_accent: hex(0xFFFFFF),
        accent_hover: hex(0xE8352E),
        accent_pressed: hex(0xB01210),
        focus_ring: hex(0xF0574F),
    },
    fonts: SYSTEM_FONTS,
    texture: None,
};

// The red of both Red themes: the brand red of Westpac, RGB 218 23 16.
const RED: gpui_kit::Rgba = hex(0xDA1710);

// The red of a typewriter ribbon, the same in both Typewriter Paper themes.
const RIBBON_RED: gpui_kit::Rgba = hex(0xA8382C);
const RIBBON_RED_HOVER: gpui_kit::Rgba = hex(0x962F24);
const RIBBON_RED_PRESSED: gpui_kit::Rgba = hex(0x82281E);
