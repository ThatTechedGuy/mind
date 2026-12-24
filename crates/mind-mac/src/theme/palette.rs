//! What: This file is responsible for the colour roles of a theme, the red of commands that delete,
//! and the shadows.
//! Why: the views draw with roles, such as "the page body", not with colours. Thus each theme
//! is only a new set of values, and no view changes.
//! How: `Palette` names the roles. Each theme in `registry` gives one `Palette` constant, made
//! at compile time from hex values.

use gpui_kit::{BoxShadow, Rgba, base::input::InputEditorStyle, point, px};

/// The colours of one theme.
// `derive` makes the compiler write common code for us: `Debug` prints the value,
// `Clone` and `Copy` let us copy it, and `PartialEq` lets us compare it with `==`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// The page body.
    pub bg_base: Rgba,
    /// The sidebar.
    pub bg_chrome: Rgba,
    /// Menus, popovers, and modals.
    pub bg_elevated: Rgba,
    /// Hover on rows, buttons, and menu items.
    pub bg_hover: Rgba,
    /// Pressed controls.
    pub bg_pressed: Rgba,
    /// The current page in the sidebar.
    pub sidebar_selected: Rgba,
    /// Selected text and blocks.
    pub text_selection: Rgba,
    /// The area behind a modal.
    pub modal_backdrop: Rgba,
    /// Body text and titles.
    pub content_primary: Rgba,
    /// Labels, sidebar text, and icons.
    pub content_secondary: Rgba,
    /// Placeholders and disabled text.
    pub content_tertiary: Rgba,
    /// Lines between items.
    pub divider: Rgba,
    /// Input and card borders.
    pub border_primary: Rgba,
    /// Primary buttons, links, and checkboxes.
    pub accent: Rgba,
    /// Text on an accent fill, such as the label of a primary button.
    pub on_accent: Rgba,
    /// The accent on hover.
    pub accent_hover: Rgba,
    /// The accent when pressed.
    pub accent_pressed: Rgba,
    /// The focus ring.
    pub focus_ring: Rgba,
}

impl Palette {
    /// The fill of a selected row in a table: the accent, pale enough for the text on it.
    pub fn selected_row(&self) -> Rgba {
        Rgba {
            a: 0.12,
            ..self.accent
        }
    }

    /// The colours of a GPUI Kit text input: its placeholder, its selection, and its caret.
    /// The text takes the colour of the element around the input.
    pub fn input_style(&self) -> InputEditorStyle {
        InputEditorStyle {
            foreground: self.content_primary.into(),
            muted_foreground: self.content_tertiary.into(),
            selection: self.text_selection.into(),
            caret: self.content_primary.into(),
            ..InputEditorStyle::default()
        }
    }
}

/// The red of the content colours, the same in all the themes. Commands that delete, such
/// as "Move to trash", and warnings use it.
pub const RED: Rgba = hex(0xCF5148);

/// The purple of the content colours, the same in all the themes. The mark of a line with both versions of
/// the same words, and the dot of the sync icon when changes met, use it. No theme has a purple accent, and
/// the mark of an assistant has the accent.
pub const PURPLE: Rgba = hex(0x9A6BB4);

/// The shadow of a modal: a wide soft shadow and a near one.
// A `fn`, not a `const`, because a list (`Vec`) cannot be made at compile time.
pub fn modal_shadow() -> Vec<BoxShadow> {
    vec![
        shadow(0x1b150030, 24., 72., -24.),
        shadow(0x2a1c0012, 8., 32., 0.),
    ]
}

/// Makes one warm-brown shadow below an element, as CSS `box-shadow: 0 <down> <blur> <spread>`.
fn shadow(colour: u32, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: gpui_kit::rgba(colour).into(),
        offset: point(px(0.), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// A pressed fill is the hover fill with this much more alpha.
pub(super) const PRESSED_ALPHA: f32 = 0.045;

/// Makes an opaque colour from a `0xRRGGBB` value.
// A `const fn` can run at compile time, thus the palettes cost nothing at run time.
pub(super) const fn hex(value: u32) -> Rgba {
    // `>>` moves the bits right and `& 0xFF` keeps the last 8 bits: one colour channel.
    rgba(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        1.,
    )
}

/// Makes a colour from CSS `rgba()` values.
pub(super) const fn rgba(red: u8, green: u8, blue: u8, alpha: f32) -> Rgba {
    Rgba {
        r: red as f32 / 255.,
        g: green as f32 / 255.,
        b: blue as f32 / 255.,
        a: alpha,
    }
}
