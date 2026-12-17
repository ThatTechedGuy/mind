//! What: This file is responsible for the themes of editor palettes: Gruvbox and Ayu.
//! Why: many people know these palettes from their code editors.
//! How: one `static` `ThemeVariant` for each theme, which `THEMES` lists.

use crate::theme::{
    fonts::SYSTEM_FONTS,
    palette::{PRESSED_ALPHA, Palette, hex, rgba},
};

use super::{Appearance, ThemeVariant};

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
