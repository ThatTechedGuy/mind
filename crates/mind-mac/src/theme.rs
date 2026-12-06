//! The values of the design standard (`docs/03-design-standard.md`) for the light, dark, and system themes.
//!
//! Each colour, size, shadow, and motion value of the design standard has a name here. A value that
//! the design standard does not give yet is an [`OpenValue`]. The owner must give each open value.

use std::time::Duration;

use gpui_kit::{BoxShadow, FontWeight, Pixels, Rgba, WindowAppearance, px, rgb, rgba};

/// The theme that the user selects in the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeSetting {
    /// Always use the light colours.
    Light,
    /// Always use the dark colours.
    Dark,
    /// Use the colours of the appearance that macOS shows.
    #[default]
    System,
}

impl ThemeSetting {
    /// Returns the appearance to draw, from this setting and the appearance of the window.
    pub fn resolve_appearance(self, window_appearance: WindowAppearance) -> Appearance {
        match self {
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
            Self::System => Appearance::from(window_appearance),
        }
    }
}

/// The set of colours that the app draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Appearance {
    /// The light colours.
    Light,
    /// The dark colours.
    Dark,
}

impl From<WindowAppearance> for Appearance {
    /// The vibrant appearances of macOS use the same colours as the plain appearances.
    fn from(window_appearance: WindowAppearance) -> Self {
        match window_appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::Light,
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::Dark,
        }
    }
}

/// A value that the design standard does not give yet (design standard section 7).
///
/// The owner must give each value. Then replace the variant with the value and remove the variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenValue {
    /// The owner must give the dark `bg-elevated` colour (Notion token "gray 140").
    DarkElevatedBackground,
    /// The owner must give the dark `bg-hover` colour. The design standard says only "translucent white".
    DarkHoverBackground,
    /// The owner must give the dark `bg-pressed` colour.
    DarkPressedBackground,
    /// The owner must give the dark colour of the selected sidebar row.
    DarkSidebarSelectedBackground,
    /// The owner must give the dark colour of selected text and selected blocks.
    DarkTextSelection,
    /// The owner must give the dark divider colour.
    DarkDivider,
    /// The owner must give the dark `border-primary` colour (Notion token "gray 120").
    DarkBorderPrimary,
    /// The owner must give the colour of the 1 px outline ring of a floating layer.
    OutlineRingColour,
    /// The owner must give the padding of a block in the editor.
    BlockPadding,
    /// The owner must give the size of the drag handle of a block.
    DragHandleSize,
    /// The owner must give the heading margins of the editor.
    EditorHeadingMargins,
    /// The owner must give each button size other than the large button.
    ButtonSizes,
    /// The owner must select the solid or the translucent highlight colours.
    HighlightStyle,
}

/// A colour that the design standard gives, or an open value that the owner must give.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThemeColour {
    /// The design standard gives this colour.
    Given(Rgba),
    /// The design standard does not give this colour yet.
    Open(OpenValue),
}

/// A colour of the app frame (design standard sections 1.1, 1.2, and 1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColourToken {
    /// `bg-base`: the page body.
    BackgroundBase,
    /// `bg-chrome`: the sidebar.
    BackgroundChrome,
    /// `bg-elevated`: menus, popovers, and modals.
    BackgroundElevated,
    /// `bg-hover`: hover on rows, buttons, and menu items.
    BackgroundHover,
    /// `bg-pressed`: pressed controls.
    BackgroundPressed,
    /// The current page in the sidebar.
    SidebarSelected,
    /// Selected text and selected blocks.
    TextSelection,
    /// The area behind a modal.
    ModalBackdrop,
    /// `content-primary`: body text and titles.
    ContentPrimary,
    /// `content-secondary`: labels, sidebar text, and icons.
    ContentSecondary,
    /// `content-tertiary`: placeholders and disabled text.
    ContentTertiary,
    /// Lines between items and table lines.
    Divider,
    /// `border-primary`: input borders and card borders.
    BorderPrimary,
    /// Blue: primary buttons, links, and checkboxes. It is the only accent colour of the app frame.
    AccentBlue,
    /// The primary button on hover.
    AccentBlueHover,
    /// The primary button when the user presses it.
    AccentBluePressed,
    /// `blue-80`: the focus ring.
    FocusRingBlue,
}

/// The alpha that `bg-pressed` adds to `bg-hover`.
pub const PRESSED_ALPHA_INCREASE: f32 = 0.045;

impl ColourToken {
    /// Returns the colour of this token in the appearance.
    pub fn colour(self, appearance: Appearance) -> ThemeColour {
        match appearance {
            Appearance::Light => ThemeColour::Given(self.light_colour()),
            Appearance::Dark => self.dark_colour(),
        }
    }

    fn light_colour(self) -> Rgba {
        let hover = rgb(0x211B17).alpha(0.05);
        match self {
            Self::BackgroundBase | Self::BackgroundElevated => rgb(0xFFFFFF),
            Self::BackgroundChrome => rgb(0xFBFBFA),
            Self::BackgroundHover => hover,
            Self::BackgroundPressed => hover.alpha(hover.a + PRESSED_ALPHA_INCREASE),
            Self::SidebarSelected => rgb(0x000000).alpha(0.03),
            Self::TextSelection => rgb(0x2383E2).alpha(0.28),
            Self::ModalBackdrop => rgb(0x0F0F0F).alpha(0.6),
            Self::ContentPrimary => rgb(0x2C2C2B),
            Self::ContentSecondary => rgb(0x7D7A75),
            Self::ContentTertiary => rgb(0x37352F).alpha(0.4),
            Self::Divider => rgb(0x37352F).alpha(0.09),
            Self::BorderPrimary => rgb(0xE6E5E3),
            Self::AccentBlue => rgb(0x2383E2),
            Self::AccentBlueHover => rgb(0x0077D4),
            Self::AccentBluePressed => rgb(0x006BC7),
            Self::FocusRingBlue => rgb(0x2783DE),
        }
    }

    fn dark_colour(self) -> ThemeColour {
        let given = |colour| ThemeColour::Given(colour);
        match self {
            Self::BackgroundBase | Self::BackgroundChrome => given(rgb(0x191919)),
            Self::BackgroundElevated => ThemeColour::Open(OpenValue::DarkElevatedBackground),
            Self::BackgroundHover => ThemeColour::Open(OpenValue::DarkHoverBackground),
            Self::BackgroundPressed => ThemeColour::Open(OpenValue::DarkPressedBackground),
            Self::SidebarSelected => ThemeColour::Open(OpenValue::DarkSidebarSelectedBackground),
            Self::TextSelection => ThemeColour::Open(OpenValue::DarkTextSelection),
            Self::ModalBackdrop => given(rgb(0x0F0F0F).alpha(0.8)),
            Self::ContentPrimary => given(rgb(0xF0EFED)),
            Self::ContentSecondary => given(rgb(0xADA9A3)),
            Self::ContentTertiary => given(rgb(0x7D7A75)),
            Self::Divider => ThemeColour::Open(OpenValue::DarkDivider),
            Self::BorderPrimary => ThemeColour::Open(OpenValue::DarkBorderPrimary),
            Self::AccentBlue
            | Self::AccentBlueHover
            | Self::AccentBluePressed
            | Self::FocusRingBlue => given(self.light_colour()),
        }
    }
}

/// A content colour that the user applies to text or to the highlight behind text (design standard section 1.4).
///
/// The choice between the solid and the translucent highlight is open: see [`OpenValue::HighlightStyle`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContentColour {
    /// The text inherits its colour and has no highlight.
    #[default]
    Default,
    /// Gray.
    Gray,
    /// Brown.
    Brown,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
    /// Red.
    Red,
}

impl ContentColour {
    /// Returns the text colour, which is the same in the two appearances.
    ///
    /// It returns `None` for [`ContentColour::Default`], because that text inherits its colour.
    pub fn text_colour(self) -> Option<Rgba> {
        let hex = match self {
            Self::Default => return None,
            Self::Gray => 0x7D7A75,
            Self::Brown => 0x9F765A,
            Self::Orange => 0xD27B2D,
            Self::Yellow => 0xCB9434,
            Self::Green => 0x50946E,
            Self::Blue => 0x387DC9,
            Self::Purple => 0x9A6BB4,
            Self::Pink => 0xC14C8A,
            Self::Red => 0xCF5148,
        };
        Some(rgb(hex))
    }

    /// Returns the solid highlight colour in the appearance, or `None` for [`ContentColour::Default`].
    pub fn solid_highlight(self, appearance: Appearance) -> Option<Rgba> {
        let (light, dark) = match self {
            Self::Default => return None,
            Self::Gray => (0xF0EFED, 0x383836),
            Self::Brown => (0xF5EDE9, 0x45362D),
            Self::Orange => (0xFBEBDE, 0x53361F),
            Self::Yellow => (0xF9F3DC, 0x504425),
            Self::Green => (0xE8F1EC, 0x263D30),
            Self::Blue => (0xE5F2FC, 0x233850),
            Self::Purple => (0xF3EBF9, 0x3C2D47),
            Self::Pink => (0xFAE9F1, 0x4E2B3C),
            Self::Red => (0xFCE9E7, 0x502C29),
        };
        match appearance {
            Appearance::Light => Some(rgb(light)),
            Appearance::Dark => Some(rgb(dark)),
        }
    }

    /// Returns the translucent highlight colour in the appearance, or `None` for [`ContentColour::Default`].
    pub fn translucent_highlight(self, appearance: Appearance) -> Option<Rgba> {
        let ((light, light_alpha), (dark, dark_alpha)) = match self {
            Self::Default => return None,
            Self::Gray => ((0x2A1C00, 0.07), (0xFFFFEB, 0.1)),
            Self::Brown => ((0x8B2E00, 0.086), (0xFFB181, 0.191)),
            Self::Orange => ((0xE06501, 0.129), (0xFF934B, 0.278)),
            Self::Yellow => ((0xD3A800, 0.137), (0xFFCD4B, 0.239)),
            Self::Green => ((0x00642D, 0.09), (0x6CFFAC, 0.156)),
            Self::Blue => ((0x007CD7, 0.094), (0x439BFF, 0.239)),
            Self::Purple => ((0x6600B2, 0.078), (0xC87DFF, 0.2)),
            Self::Pink => ((0xC5005D, 0.086), (0xFF67B1, 0.23)),
            Self::Red => ((0xDF1600, 0.094), (0xFF685C, 0.239)),
        };
        match appearance {
            Appearance::Light => Some(rgb(light).alpha(light_alpha)),
            Appearance::Dark => Some(rgb(dark).alpha(dark_alpha)),
        }
    }
}

/// The font stack of the UI and the page text. The first font that macOS has is the font.
pub const FONT_SANS: &[&str] = &[
    "system-ui",
    "-apple-system",
    "Segoe UI",
    "Helvetica",
    "Apple Color Emoji",
    "Arial",
    "sans-serif",
];

/// The font stack of code.
pub const FONT_MONO: &[&str] = &["Menlo", "Courier", "monospace"];

/// The regular font weight.
pub const FONT_WEIGHT_REGULAR: FontWeight = FontWeight(450.0);
/// The medium font weight.
pub const FONT_WEIGHT_MEDIUM: FontWeight = FontWeight(550.0);
/// The semibold font weight.
pub const FONT_WEIGHT_SEMIBOLD: FontWeight = FontWeight(650.0);
/// The bold font weight.
pub const FONT_WEIGHT_BOLD: FontWeight = FontWeight(750.0);

/// The line height of body text, as a multiple of the font size.
pub const BODY_LINE_HEIGHT_RATIO: f32 = 1.5;
/// The line height of headings, as a multiple of the font size.
pub const HEADING_LINE_HEIGHT_RATIO: f32 = 1.3;

/// A step of the type scale (design standard section 2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextStyle {
    /// The page title.
    PageTitle,
    /// Heading 1.
    Heading1,
    /// Heading 2.
    Heading2,
    /// Heading 3.
    Heading3,
    /// Heading 4.
    Heading4,
    /// The text of a page.
    PageBody,
    /// The usual text of the UI. Sidebar rows use it with the medium weight.
    UiBody,
    /// Small text of the UI, for example sidebar section labels. No UI text is smaller.
    UiSmall,
}

impl TextStyle {
    /// Returns the font size.
    pub fn font_size(self) -> Pixels {
        match self {
            Self::PageTitle => px(40.0),
            Self::Heading1 => px(30.0),
            Self::Heading2 => px(24.0),
            Self::Heading3 => px(20.0),
            Self::Heading4 => px(18.0),
            Self::PageBody => px(16.0),
            Self::UiBody => px(14.0),
            Self::UiSmall => px(12.0),
        }
    }

    /// Returns the line height.
    pub fn line_height(self) -> Pixels {
        match self {
            Self::PageTitle => px(48.0),
            Self::Heading1 => px(39.0),
            Self::Heading2 => px(31.2),
            Self::Heading3 => px(26.0),
            Self::Heading4 => px(23.4),
            Self::PageBody => px(24.0),
            Self::UiBody => px(20.0),
            Self::UiSmall => px(16.0),
        }
    }

    /// Returns the font weight.
    pub fn font_weight(self) -> FontWeight {
        match self {
            Self::PageTitle => FONT_WEIGHT_BOLD,
            Self::Heading1 | Self::Heading2 | Self::Heading3 | Self::Heading4 => {
                FONT_WEIGHT_SEMIBOLD
            }
            Self::PageBody | Self::UiBody | Self::UiSmall => FONT_WEIGHT_REGULAR,
        }
    }
}

/// The spacing steps. Most layouts use the multiples of 4 px.
pub const SPACING_STEPS: [Pixels; 26] = [
    px(0.0),
    px(2.0),
    px(4.0),
    px(6.0),
    px(8.0),
    px(10.0),
    px(12.0),
    px(14.0),
    px(16.0),
    px(18.0),
    px(20.0),
    px(22.0),
    px(24.0),
    px(28.0),
    px(30.0),
    px(32.0),
    px(36.0),
    px(40.0),
    px(44.0),
    px(48.0),
    px(52.0),
    px(56.0),
    px(64.0),
    px(72.0),
    px(80.0),
    px(96.0),
];

/// The corner radius steps. Use [`RADIUS_FULL`] for a fully round corner.
pub const RADIUS_STEPS: [Pixels; 11] = [
    px(0.0),
    px(2.0),
    px(4.0),
    px(6.0),
    px(8.0),
    px(10.0),
    px(12.0),
    px(14.0),
    px(16.0),
    px(20.0),
    px(24.0),
];
/// The corner radius that makes a fully round corner.
pub const RADIUS_FULL: Pixels = px(9999.0);

/// The maximum width of the page content. It includes the side padding.
pub const PAGE_CONTENT_MAX_WIDTH: Pixels = px(900.0);
/// The side padding of the page content on the Mac.
pub const PAGE_SIDE_PADDING: Pixels = px(96.0);
/// The minimum side padding in a window that is narrower than the page content.
pub const NARROW_WINDOW_MIN_SIDE_PADDING: Pixels = px(20.0);
/// The default width of the sidebar.
pub const SIDEBAR_DEFAULT_WIDTH: Pixels = px(240.0);
/// The minimum width to which the user can set the sidebar.
pub const SIDEBAR_MIN_WIDTH: Pixels = px(240.0);
/// The maximum width to which the user can set the sidebar.
pub const SIDEBAR_MAX_WIDTH: Pixels = px(480.0);
/// The height of the topbar.
pub const TOPBAR_HEIGHT: Pixels = px(44.0);
/// The indent of a nested block, as a multiple of the font size. At body size, it is 24 px.
pub const NESTED_BLOCK_INDENT_EM: f32 = 1.5;
/// A modal in a window narrower than this width uses the compact layout.
pub const COMPACT_MODAL_WINDOW_WIDTH: Pixels = px(900.0);

/// Returns the side padding of the page in a window that is narrower than the page content.
///
/// The design standard gives `max((width − 900) / 2, 20)`.
pub fn narrow_window_side_padding(window_width: Pixels) -> Pixels {
    let centred_padding = (window_width - PAGE_CONTENT_MAX_WIDTH) * 0.5;
    centred_padding.max(NARROW_WINDOW_MIN_SIDE_PADDING)
}

/// The space above the page header. The design standard infers this value.
pub const PAGE_HEADER_TOP_SPACE: Pixels = px(102.0);
/// The top padding of the page title. The design standard infers this value.
pub const PAGE_TITLE_TOP_PADDING: Pixels = px(20.0);

/// The height of a sidebar row.
pub const SIDEBAR_ROW_HEIGHT: Pixels = px(30.0);
/// The left and right padding of a sidebar row.
pub const SIDEBAR_ROW_SIDE_PADDING: Pixels = px(8.0);
/// The corner radius of a sidebar row.
pub const SIDEBAR_ROW_RADIUS: Pixels = px(6.0);
/// The minimum width of a menu.
pub const MENU_MIN_WIDTH: Pixels = px(200.0);
/// The left and right padding of a menu item.
pub const MENU_ITEM_SIDE_PADDING: Pixels = px(8.0);
/// The top and bottom padding of a menu item on the Mac.
pub const MENU_ITEM_VERTICAL_PADDING: Pixels = px(4.0);
/// The corner radius of a menu item.
pub const MENU_ITEM_RADIUS: Pixels = px(6.0);
/// The height of a text input.
pub const TEXT_INPUT_HEIGHT: Pixels = px(28.0);
/// The top and bottom padding of a text input.
pub const TEXT_INPUT_VERTICAL_PADDING: Pixels = px(3.0);
/// The left and right padding of a text input.
pub const TEXT_INPUT_SIDE_PADDING: Pixels = px(6.0);
/// The height of a large button. The other button sizes are open: see [`OpenValue::ButtonSizes`].
pub const LARGE_BUTTON_HEIGHT: Pixels = px(36.0);
/// The width of the focus ring. It shows on keyboard focus only.
pub const FOCUS_RING_WIDTH: Pixels = px(2.0);

/// A shadow of a floating layer (design standard section 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShadowToken {
    /// `shadow-sm`: small floating items.
    Small,
    /// `shadow-md`: menus and popovers.
    Medium,
    /// `shadow-lg`: large floating panels.
    Large,
    /// `shadow-xl`: modals.
    ExtraLarge,
}

impl ShadowToken {
    /// Returns the two layers of the shadow, in the CSS order.
    pub fn box_shadows(self) -> [BoxShadow; 2] {
        let layer = |offset_y: f32, blur: f32, spread: f32, colour: u32| {
            BoxShadow::new(px(0.0), px(offset_y), rgba(colour).into())
                .blur_radius(px(blur))
                .spread_radius(px(spread))
        };
        match self {
            Self::Small => [
                layer(4.0, 12.0, 0.0, 0x42230308),
                layer(1.0, 2.0, 0.0, 0x42230308),
            ],
            Self::Medium => [
                layer(8.0, 12.0, 0.0, 0x42230308),
                layer(2.0, 6.0, 0.0, 0x42230308),
            ],
            Self::Large => [
                layer(20.0, 24.0, 0.0, 0x2A1C0012),
                layer(5.0, 8.0, 0.0, 0x42230308),
            ],
            Self::ExtraLarge => [
                layer(24.0, 72.0, -24.0, 0x1B150030),
                layer(8.0, 32.0, 0.0, 0x2A1C0012),
            ],
        }
    }
}

/// The width of the translucent ring at the edge of a floating layer. Its colour is open: see [`OpenValue::OutlineRingColour`].
pub const OUTLINE_RING_WIDTH: Pixels = px(1.0);

/// Tells if the outline ring is inside the edge of a floating layer. It is inside only in dark mode.
pub fn is_outline_ring_inset(appearance: Appearance) -> bool {
    appearance == Appearance::Dark
}

/// The blur radius of the backdrop blur. Use it on one overlay only.
pub const BACKDROP_BLUR_RADIUS: Pixels = px(48.0);
/// The blur radius of the fade mask at the end of a clipped preview.
pub const FADE_MASK_BLUR_RADIUS: Pixels = px(6.0);
/// The position where the gradient of the fade mask becomes fully black, as a fraction of its length.
pub const FADE_MASK_OPAQUE_STOP: f32 = 0.4;
/// The opacity of a disabled control.
pub const DISABLED_OPACITY: f32 = 0.4;

/// The z-index of an overlay.
pub const OVERLAY_LAYER: u32 = 200;
/// The z-index of a modal backdrop.
pub const MODAL_BACKDROP_LAYER: u32 = 999;
/// The z-index of a system overlay.
pub const SYSTEM_OVERLAY_LAYER: u32 = 10_000;

/// A CSS `cubic-bezier()` timing curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    control_points: [f32; 4],
}

impl CubicBezier {
    /// Makes a curve from the two control points, in the CSS order `x1, y1, x2, y2`.
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self {
            control_points: [x1, y1, x2, y2],
        }
    }

    /// Returns the control points in the CSS order `x1, y1, x2, y2`.
    pub fn control_points(self) -> [f32; 4] {
        self.control_points
    }
}

/// `ease-default`.
pub const EASE_DEFAULT: CubicBezier = CubicBezier::new(0.45, 0.0, 0.55, 1.0);
/// `ease-enter`.
pub const EASE_ENTER: CubicBezier = CubicBezier::new(0.33, 1.0, 0.68, 1.0);
/// `ease-exit`.
pub const EASE_EXIT: CubicBezier = CubicBezier::new(0.55, 0.0, 0.45, 1.0);
/// The CSS keyword `ease`. CSS defines its control points.
pub const EASE: CubicBezier = CubicBezier::new(0.25, 0.1, 0.25, 1.0);
/// The CSS keyword `ease-out`. CSS defines its control points.
pub const EASE_OUT: CubicBezier = CubicBezier::new(0.0, 0.0, 0.58, 1.0);
/// A spring with overshoot. Only a few components use it.
pub const EASE_SPRING: CubicBezier = CubicBezier::new(0.34, 1.56, 0.64, 1.0);

/// `duration-default`.
pub const DURATION_DEFAULT: Duration = Duration::from_millis(200);
/// The duration of a hover fill, with [`EASE_OUT`]. This is the most frequent transition.
pub const HOVER_FILL_DURATION: Duration = Duration::from_millis(100);
/// The duration of the hover fill of a sidebar row, with [`EASE`].
pub const SIDEBAR_ROW_HOVER_DURATION: Duration = Duration::from_millis(150);
/// The duration of the fade of a small control that shows and hides, with [`EASE_OUT`].
pub const SMALL_CONTROL_FADE_DURATION: Duration = Duration::from_millis(100);
/// The duration of a small move, with [`EASE_OUT`].
pub const SMALL_MOVE_DURATION: Duration = Duration::from_millis(200);
/// The duration of the sidebar slide and of the fade-in of the block handle, with [`EASE`].
pub const SIDEBAR_SLIDE_DURATION: Duration = Duration::from_millis(200);
/// The duration of a move with [`EASE_SPRING`].
pub const SPRING_DURATION: Duration = Duration::from_millis(250);
/// The delay between two breadcrumb items that expand from the centre.
pub const BREADCRUMB_STAGGER: Duration = Duration::from_millis(35);
/// The duration of each transition and animation when the "reduce motion" setting of macOS is on.
pub const REDUCED_MOTION_DURATION: Duration = Duration::from_micros(10);

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the WCAG contrast ratio of two opaque colours.
    fn contrast_ratio(first: Rgba, second: Rgba) -> f32 {
        let luminance = |colour: Rgba| {
            let linear = |channel: f32| {
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
        };
        let (darker, lighter) = {
            let (first, second) = (luminance(first), luminance(second));
            (first.min(second), first.max(second))
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    fn given(token: ColourToken, appearance: Appearance) -> Rgba {
        match token.colour(appearance) {
            ThemeColour::Given(colour) => colour,
            ThemeColour::Open(open_value) => panic!("{token:?} is open: {open_value:?}"),
        }
    }

    #[test]
    fn system_setting_follows_the_window_appearance() {
        let cases = [
            (WindowAppearance::Light, Appearance::Light),
            (WindowAppearance::VibrantLight, Appearance::Light),
            (WindowAppearance::Dark, Appearance::Dark),
            (WindowAppearance::VibrantDark, Appearance::Dark),
        ];
        for (window_appearance, expected) in cases {
            assert_eq!(
                ThemeSetting::System.resolve_appearance(window_appearance),
                expected
            );
            assert_eq!(
                ThemeSetting::Light.resolve_appearance(window_appearance),
                Appearance::Light
            );
            assert_eq!(
                ThemeSetting::Dark.resolve_appearance(window_appearance),
                Appearance::Dark
            );
        }
    }

    /// The design standard gives these ratios (sections 1.2 and 6). A wrong hex value changes them.
    #[test]
    fn text_contrast_agrees_with_the_design_standard() {
        let cases = [
            (Appearance::Light, ColourToken::ContentPrimary, 14.0),
            (Appearance::Light, ColourToken::ContentSecondary, 4.3),
            (Appearance::Dark, ColourToken::ContentPrimary, 15.3),
            (Appearance::Dark, ColourToken::ContentSecondary, 7.5),
            (Appearance::Dark, ColourToken::ContentTertiary, 4.1),
            (Appearance::Light, ColourToken::AccentBlue, 3.9),
        ];
        for (appearance, token, expected) in cases {
            let page = given(ColourToken::BackgroundBase, appearance);
            let ratio = contrast_ratio(given(token, appearance), page);
            assert!(
                (ratio - expected).abs() < 0.05,
                "{token:?} in {appearance:?}: {ratio}"
            );
        }
    }

    #[test]
    fn yellow_text_has_the_lowest_contrast_and_only_pink_passes_aa() {
        let white = rgb(0xFFFFFF);
        let yellow = contrast_ratio(ContentColour::Yellow.text_colour().unwrap(), white);
        assert!((yellow - 2.7).abs() < 0.05, "yellow: {yellow}");
        let colours = [
            ContentColour::Gray,
            ContentColour::Brown,
            ContentColour::Orange,
            ContentColour::Yellow,
            ContentColour::Green,
            ContentColour::Blue,
            ContentColour::Purple,
            ContentColour::Pink,
            ContentColour::Red,
        ];
        for colour in colours {
            let ratio = contrast_ratio(colour.text_colour().unwrap(), white);
            // The design standard rounds each ratio to one decimal. Pink is 4.4997.
            let rounded_ratio = (ratio * 10.0).round() / 10.0;
            assert_eq!(
                rounded_ratio >= 4.5,
                colour == ContentColour::Pink,
                "{colour:?}: {ratio}"
            );
            assert!(ratio >= yellow, "{colour:?}: {ratio}");
        }
    }

    #[test]
    fn pressed_fill_adds_alpha_to_the_hover_fill() {
        let hover = given(ColourToken::BackgroundHover, Appearance::Light);
        let pressed = given(ColourToken::BackgroundPressed, Appearance::Light);
        assert_eq!(
            (pressed.r, pressed.g, pressed.b),
            (hover.r, hover.g, hover.b)
        );
        assert!((pressed.a - 0.095).abs() < 1e-6);
    }

    #[test]
    fn open_dark_colours_stay_open() {
        let open_tokens = [
            (
                ColourToken::BackgroundElevated,
                OpenValue::DarkElevatedBackground,
            ),
            (ColourToken::BackgroundHover, OpenValue::DarkHoverBackground),
            (
                ColourToken::BackgroundPressed,
                OpenValue::DarkPressedBackground,
            ),
            (
                ColourToken::SidebarSelected,
                OpenValue::DarkSidebarSelectedBackground,
            ),
            (ColourToken::TextSelection, OpenValue::DarkTextSelection),
            (ColourToken::Divider, OpenValue::DarkDivider),
            (ColourToken::BorderPrimary, OpenValue::DarkBorderPrimary),
        ];
        for (token, open_value) in open_tokens {
            assert_eq!(
                token.colour(Appearance::Dark),
                ThemeColour::Open(open_value)
            );
        }
    }

    #[test]
    fn default_content_colour_has_no_colour() {
        assert_eq!(ContentColour::Default.text_colour(), None);
        assert_eq!(
            ContentColour::Default.solid_highlight(Appearance::Dark),
            None
        );
        assert_eq!(
            ContentColour::Default.translucent_highlight(Appearance::Light),
            None
        );
    }

    #[test]
    fn narrow_window_padding_centres_the_content_and_keeps_the_minimum() {
        assert_eq!(narrow_window_side_padding(px(1000.0)), px(50.0));
        assert_eq!(narrow_window_side_padding(px(920.0)), px(20.0));
        assert_eq!(narrow_window_side_padding(px(600.0)), px(20.0));
    }

    #[test]
    fn line_heights_follow_the_ratios() {
        for style in [
            TextStyle::PageBody,
            TextStyle::Heading2,
            TextStyle::Heading4,
        ] {
            let ratio = match style {
                TextStyle::PageBody => BODY_LINE_HEIGHT_RATIO,
                _ => HEADING_LINE_HEIGHT_RATIO,
            };
            let expected = style.font_size() * ratio;
            assert!(
                (f32::from(style.line_height()) - f32::from(expected)).abs() < 1e-3,
                "{style:?}"
            );
        }
    }
}
