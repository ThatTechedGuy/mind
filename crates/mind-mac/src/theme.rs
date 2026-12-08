//! What: the colours and sizes of the app, and the theme that the user selects.
//! Why: one copy of each value keeps all the views the same and makes a change easy.
//! How: two palettes, light and dark, as constants. A global `Theme` points to the active one.

use gpui_kit::{
    App, BoxShadow, FontWeight, Global, Pixels, Rgba, Window, WindowAppearance,
    base::input::InputEditorStyle, point, px,
};

/// The colours of one appearance, light or dark.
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
    /// Primary buttons, links, and checkboxes. The same in both appearances.
    pub accent: Rgba,
    /// The accent on hover.
    pub accent_hover: Rgba,
    /// The accent when pressed.
    pub accent_pressed: Rgba,
    /// The focus ring.
    pub focus_ring: Rgba,
}

impl Palette {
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

/// The light palette.
pub const LIGHT: Palette = Palette {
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
    accent: ACCENT,
    accent_hover: ACCENT_HOVER,
    accent_pressed: ACCENT_PRESSED,
    focus_ring: FOCUS_RING,
};

/// The dark palette. The sidebar is a little lighter than the page, as in the Notion app, thus
/// the user sees where it ends.
pub const DARK: Palette = Palette {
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
    accent: ACCENT,
    accent_hover: ACCENT_HOVER,
    accent_pressed: ACCENT_PRESSED,
    focus_ring: FOCUS_RING,
};

/// The red of the content colours, the same in both appearances. Commands that delete, such
/// as "Move to trash", and warnings use it.
pub const RED: Rgba = hex(0xCF5148);

/// The default width of the sidebar.
pub const SIDEBAR_WIDTH: Pixels = px(240.);

/// The height of the bar above a note, and of the other bars at the top of a panel.
pub const TOP_BAR_HEIGHT: Pixels = px(44.);

/// The height of the row of tabs at the top of the window, as in Notion. The window buttons
/// sit in it.
pub const TAB_BAR_HEIGHT: Pixels = px(36.);

/// The narrowest that a tab gets. When more tabs do not fit, the row scrolls.
pub const TAB_MIN_WIDTH: Pixels = px(36.);

/// The widest that a tab gets.
pub const TAB_MAX_WIDTH: Pixels = px(200.);

/// The narrowest inactive tab that has a × button. As in Notion, a narrower tab has no ×, thus
/// a click near its start does not close it by accident. The active tab always has a ×.
pub const TAB_CLOSE_MIN_WIDTH: Pixels = px(52.);

/// The size of a button with only an icon in the tab bar, such as +.
pub const TAB_BAR_BUTTON: Pixels = px(24.);

// The spacing scale. Each padding, margin, gap, and offset of the app is one of these values,
// thus the edges of all the parts line up. `SPACE` is the unit. The other steps are halves
// and doubles of it, and 12 px between them.

/// 2 px: between the rows of one list, and between the blocks of a page.
pub const SPACE_2XS: Pixels = px(2.);

/// 4 px: between the lines of one group, and between an icon and a short label.
pub const SPACE_XS: Pixels = px(4.);

/// 8 px, the unit: around and between the tabs, buttons, and rows, and between the edge of a
/// row or a tab and its text.
pub const SPACE: Pixels = px(8.);

/// 12 px: the inner edge of a pill, and the space between a title and the rows below it.
pub const SPACE_M: Pixels = px(12.);

/// 16 px: between the parts of a screen, such as a title, the tabs, and a table.
pub const SPACE_L: Pixels = px(16.);

/// 24 px: above a group of settings, and around the content of a panel.
pub const SPACE_XL: Pixels = px(24.);

/// 48 px: the margin around a full screen, such as the Library or a settings tab.
pub const SPACE_2XL: Pixels = px(48.);

/// The width of a border or a divider line.
pub const BORDER: Pixels = px(1.);

/// The space between the edge of a box with a border, such as a tab, a field, or a button, and
/// its text: `SPACE` less `BORDER`. With the border, the text is one space in, as in a row with
/// no border.
pub const SPACE_IN_BORDER: Pixels = px(8. - 1.);

/// The height of the tabs, the small buttons, the pills, and the text inputs.
pub const CONTROL_HEIGHT: Pixels = px(28.);

/// The height of a row of a table, and of its header.
pub const TABLE_ROW_HEIGHT: Pixels = px(32.);

/// The size of an icon.
pub const ICON_SIZE: Pixels = px(16.);

/// The size of a button with only an icon in a row or a tab, such as × or +.
pub const ICON_BUTTON: Pixels = px(20.);

/// The width of a menu.
pub const MENU_WIDTH: Pixels = px(220.);

/// The width of a menu with longer text, such as the menu of a note with its word count.
pub const MENU_WIDTH_WIDE: Pixels = px(240.);

/// The width of a modal panel, such as the settings and the search window. In a small window,
/// the panel gets narrower.
pub const MODAL_WIDTH: Pixels = px(880.);

/// The height of a modal panel. In a small window, the panel gets shorter.
pub const MODAL_HEIGHT: Pixels = px(560.);

/// The widest that the content of a full screen gets, such as a page or the Library.
pub const PAGE_WIDTH: Pixels = px(900.);

/// The height of a row in a list, such as the sidebar or the settings tabs.
pub const ROW_HEIGHT: Pixels = px(30.);

/// The corner radius of rows, buttons, and other small controls.
pub const RADIUS_SMALL: Pixels = px(6.);

/// The corner radius of modals, menus, and cards.
pub const RADIUS_LARGE: Pixels = px(10.);

/// The corner radius of a pill: as round as its height allows.
pub const RADIUS_FULL: Pixels = px(9999.);

/// Small text: section labels and hints.
pub const TEXT_SMALL: Pixels = px(12.);

/// The line height of small text.
pub const LINE_SMALL: Pixels = px(16.);

/// The title of a tab, as in Notion.
pub const TEXT_TAB: Pixels = px(13.);

/// The text of the app frame: the sidebar, menus, and settings.
pub const TEXT_UI: Pixels = px(14.);

/// The line height of a paragraph of small or UI text, such as the preview in the search
/// window.
pub const LINE_UI: Pixels = px(20.);

/// The text of a page.
pub const TEXT_BODY: Pixels = px(16.);

/// The line height of the text of a page.
pub const LINE_BODY: Pixels = px(24.);

/// A heading of a screen, such as "Library".
pub const TEXT_HEADING: Pixels = px(30.);

/// The line height of a heading.
pub const LINE_HEADING: Pixels = px(40.);

/// The title of a page in a preview, smaller than on the page.
pub const TEXT_PREVIEW_TITLE: Pixels = px(24.);

/// The title of a page.
pub const TEXT_TITLE: Pixels = px(40.);

/// The line height of the title of a page.
pub const LINE_TITLE: Pixels = px(48.);

/// The weight of the text of a page.
pub const WEIGHT_REGULAR: FontWeight = FontWeight(450.);

/// The weight of labels and row text.
pub const WEIGHT_MEDIUM: FontWeight = FontWeight(550.);

/// The weight of the title of a page.
pub const WEIGHT_BOLD: FontWeight = FontWeight(750.);

/// The widest that the text of a page gets: 900 px less 96 px of padding at each side.
pub const PAGE_TEXT_WIDTH: Pixels = px(708.);

/// The smallest space at each side of the text of a page, in a narrow window.
pub const PAGE_MIN_SIDE_PADDING: Pixels = px(20.);

/// The space between the top bar and the title of a page: the space above the page header,
/// and the top padding of the title.
pub const PAGE_TITLE_TOP: Pixels = px(102. + 20.);

/// The space above and below the text of a block.
pub const BLOCK_PADDING_Y: Pixels = px(3.);

/// The space at each side of the text of a block.
pub const BLOCK_PADDING_X: Pixels = px(2.);

/// The space between two blocks.
pub const BLOCK_GAP: Pixels = px(2.);

/// The shadow of a small floating item, such as the frame meter.
// A `fn`, not a `const`, because a list (`Vec`) cannot be made at compile time.
pub fn small_shadow() -> Vec<BoxShadow> {
    vec![
        shadow(0x42230308, 4., 12., 0.),
        shadow(0x42230308, 1., 2., 0.),
    ]
}

/// The shadow of a modal: a wide soft shadow and a near one.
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
const PRESSED_ALPHA: f32 = 0.045;
const ACCENT: Rgba = hex(0x2383E2);
const ACCENT_HOVER: Rgba = hex(0x0077D4);
const ACCENT_PRESSED: Rgba = hex(0x006BC7);
const FOCUS_RING: Rgba = hex(0x2783DE);

/// Makes an opaque colour from a `0xRRGGBB` value.
// A `const fn` can run at compile time, thus the palettes above cost nothing at run time.
const fn hex(value: u32) -> Rgba {
    // `>>` moves the bits right and `& 0xFF` keeps the last 8 bits: one colour channel.
    rgba(
        ((value >> 16) & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        (value & 0xFF) as u8,
        1.,
    )
}

/// Makes a colour from CSS `rgba()` values.
const fn rgba(red: u8, green: u8, blue: u8, alpha: f32) -> Rgba {
    Rgba {
        r: red as f32 / 255.,
        g: green as f32 / 255.,
        b: blue as f32 / 255.,
        a: alpha,
    }
}

/// The appearance that the user selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    /// Always light.
    Light,
    /// Always dark.
    Dark,
    /// The same as macOS. It changes when macOS changes.
    // `#[default]` makes this the value of `ThemeChoice::default()`.
    #[default]
    System,
}

/// The active theme: the choices of the user and the palette that they give.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    choice: ThemeChoice,
    // `&'static` is a reference to a value that lives as long as the program: one of the
    // two constants above. Thus a theme copies a pointer, not all the colours.
    palette: &'static Palette,
    /// Whether the side peek has a background a little different from the page.
    side_peek_tinted: bool,
}

// A GPUI global is one value for the whole app. All windows use the same theme.
impl Global for Theme {}

impl Theme {
    /// Sets the global theme from the choice of the user and the appearance of `window`.
    ///
    /// Call it again when macOS changes its appearance, because the system choice follows it.
    pub fn apply(choice: ThemeChoice, window: &Window, cx: &mut App) {
        // `match` must name every case, thus a new choice cannot be forgotten here.
        let palette = match choice {
            ThemeChoice::Light => &LIGHT,
            ThemeChoice::Dark => &DARK,
            ThemeChoice::System => match window.appearance() {
                WindowAppearance::Light | WindowAppearance::VibrantLight => &LIGHT,
                WindowAppearance::Dark | WindowAppearance::VibrantDark => &DARK,
            },
        };
        // A change of the theme keeps the choice for the side peek. It is tinted at the start.
        let side_peek_tinted = cx
            .try_global::<Theme>()
            .is_none_or(|theme| theme.side_peek_tinted);
        cx.set_global(Theme {
            choice,
            palette,
            side_peek_tinted,
        });
        // GPUI Kit parts, such as scroll bars, have their own theme. Keep it the same as ours.
        let kit_mode = if *palette == DARK {
            gpui_kit::component::ThemeMode::Dark
        } else {
            gpui_kit::component::ThemeMode::Light
        };
        gpui_kit::component::Theme::change(kit_mode, None, cx);
        // GPUI Kit menus and buttons use these colours. Ours replace them, thus a menu has the
        // colours of the rest of the app: an elevated fill, our text, and our hover fill.
        let kit = gpui_kit::component::Theme::global_mut(cx);
        kit.popover = palette.bg_elevated.into();
        kit.popover_foreground = palette.content_primary.into();
        kit.foreground = palette.content_primary.into();
        kit.accent = palette.bg_hover.into();
        kit.accent_foreground = palette.content_primary.into();
        kit.danger = RED.into();
        // The lines between the groups of a menu, and the grey of disabled menu items.
        kit.border = palette.divider.into();
        kit.muted_foreground = palette.content_secondary.into();
        // The kit reads some colours from tokens that it makes from the colours above.
        kit.tokens = (**kit).into();
        cx.refresh_windows();
    }

    /// Returns the global theme. `Theme::apply` must run first.
    pub fn global(cx: &App) -> &Theme {
        cx.global::<Theme>()
    }

    /// Returns the choice of the user.
    pub fn choice(&self) -> ThemeChoice {
        self.choice
    }

    /// Returns the colours to draw with.
    pub fn palette(&self) -> &'static Palette {
        self.palette
    }

    /// Returns `true` when the side peek has a background a little different from the page.
    pub fn side_peek_tinted(&self) -> bool {
        self.side_peek_tinted
    }

    /// Gives the side peek a background a little different from the page, or the colour of
    /// the page, and draws all the windows again.
    pub fn set_side_peek_tinted(tinted: bool, cx: &mut App) {
        cx.global_mut::<Theme>().side_peek_tinted = tinted;
        cx.refresh_windows();
    }

    /// The background of the side peek. The tinted background is the colour of the sidebar:
    /// a little darker than the page in light mode, and a little lighter in dark mode.
    pub fn side_peek_background(&self) -> Rgba {
        if self.side_peek_tinted {
            self.palette.bg_chrome
        } else {
            self.palette.bg_base
        }
    }

    /// Returns `true` when the palette is the dark palette.
    pub fn is_dark(&self) -> bool {
        *self.palette == DARK
    }
}
