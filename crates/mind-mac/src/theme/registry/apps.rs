//! What: This file is responsible for the themes of apps: Mind, Notion, and Amp.
//! Why: users of those apps find their colours here.
//! How: one `static` `ThemeVariant` for each theme, which `THEMES` lists.

use crate::theme::{
    fonts::SYSTEM_FONTS,
    palette::{PRESSED_ALPHA, Palette, hex, rgba},
};

use super::{Appearance, ThemeVariant};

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

// The blue of Notion, the same in both Notion themes.
const NOTION_BLUE: gpui_kit::Rgba = hex(0x2383E2);
const NOTION_BLUE_HOVER: gpui_kit::Rgba = hex(0x0077D4);
const NOTION_BLUE_PRESSED: gpui_kit::Rgba = hex(0x006BC7);
const NOTION_FOCUS_RING: gpui_kit::Rgba = hex(0x2783DE);
