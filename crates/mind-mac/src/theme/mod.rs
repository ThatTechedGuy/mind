//! What: This file is responsible for the theme of the app. It has the theme that the user selects,
//! and the colours, fonts, sizes, and text styles that all the views draw with.
//! Why: one copy of each value keeps all the views the same and makes a change easy.
//! How: `registry` holds the themes, `palette` the colour roles, `content` the content colours
//! and the look of code and links, `code` the colours of the tokens of code, `fonts` and
//! `texture` the other parts of a theme, `spacing` and `typography` the sizes as constants, and
//! `motion` the animations.
//! This module gives all of them one path, `crate::theme`. A global `Theme` holds the settings
//! of the user and points to the active theme.

mod code;
mod content;
mod fonts;
mod motion;
mod palette;
mod registry;
mod spacing;
mod texture;
mod typography;

pub use code::*;
pub use content::*;
pub use fonts::*;
pub use motion::*;
pub use palette::*;
pub use registry::*;
pub use spacing::*;
pub use texture::*;
pub use typography::*;

use gpui_kit::{App, Global, Pixels, Rems, Rgba, WindowAppearance};

/// Which of the two themes of the user shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    /// Always the light theme.
    Light,
    /// Always the dark theme.
    Dark,
    /// The theme of the macOS appearance. It changes when macOS changes.
    // `#[default]` makes this the value of `ThemeMode::default()`.
    #[default]
    System,
}

/// The theme settings of the user. The preferences file keeps them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeSettings {
    /// Light, dark, or the same as macOS.
    pub mode: ThemeMode,
    /// The theme of light mode.
    // `&'static` is a reference to a value that lives as long as the program: one of the
    // themes of the registry. Thus the settings copy a pointer, not all the colours.
    pub light: &'static ThemeVariant,
    /// The theme of dark mode.
    pub dark: &'static ThemeVariant,
    /// Whether the side peek has a background a little different from the page.
    pub side_peek_tinted: bool,
    /// Whether Mind picks a new light theme and a new dark theme at each start.
    pub random: bool,
    /// The fonts of the Typewriter Paper themes. The user can change only these fonts.
    pub paper_fonts: ThemeFonts,
    /// The zoom of the app, one of `ZOOM_LEVELS`: 1.0 is 100%.
    pub zoom: f32,
}

impl ThemeSettings {
    /// Returns the settings with a different light theme and a different dark theme, each
    /// picked at random. The mode stays, thus light or dark follows it as before.
    pub fn shuffled(self) -> Self {
        Self {
            light: random_other(self.light),
            dark: random_other(self.dark),
            ..self
        }
    }
}

/// Returns a random theme with the appearance of `current`, but not `current`.
fn random_other(current: &'static ThemeVariant) -> &'static ThemeVariant {
    // The standard library has no random numbers, but each `RandomState` has random keys
    // from the OS. A hash with them is a random number, good enough to pick a theme.
    use std::hash::{BuildHasher as _, RandomState};
    let others: Vec<_> = THEMES
        .into_iter()
        .filter(|theme| theme.appearance == current.appearance && theme.id != current.id)
        .collect();
    let index = RandomState::new().hash_one(current.id) as usize % others.len();
    others[index]
}

impl Default for ThemeSettings {
    /// The same as macOS, with the Mind themes and a tinted side peek.
    fn default() -> Self {
        Self {
            mode: ThemeMode::System,
            light: &MIND_LIGHT,
            dark: &MIND_DARK,
            side_peek_tinted: true,
            random: false,
            paper_fonts: PAPER_FONTS,
            zoom: 1.,
        }
    }
}

/// The active theme: the settings of the user and the theme that they give.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    settings: ThemeSettings,
    variant: &'static ThemeVariant,
    /// The paper fonts that show while the pointer is on a font in a menu of the settings, or
    /// `None`. They are not saved: a pick saves them, and a menu that closes removes them.
    font_preview: Option<ThemeFonts>,
}

// A GPUI global is one value for the whole app. All windows use the same theme.
impl Global for Theme {}

impl Theme {
    /// Sets the global theme from the settings of the user and the macOS appearance, and
    /// draws all the windows again.
    ///
    /// Call it again when macOS changes its appearance, because system mode follows it.
    pub fn apply(settings: ThemeSettings, appearance: WindowAppearance, cx: &mut App) {
        // `match` must name every case, thus a new mode cannot be forgotten here.
        let variant = match settings.mode {
            ThemeMode::Light => settings.light,
            ThemeMode::Dark => settings.dark,
            ThemeMode::System => match appearance {
                WindowAppearance::Light | WindowAppearance::VibrantLight => settings.light,
                WindowAppearance::Dark | WindowAppearance::VibrantDark => settings.dark,
            },
        };
        cx.set_global(Theme {
            settings,
            variant,
            font_preview: None,
        });
        let palette = &variant.palette;
        // GPUI Kit parts, such as scroll bars, have their own theme. Keep it the same as ours.
        let kit_mode = match variant.appearance {
            Appearance::Light => gpui_kit::component::ThemeMode::Light,
            Appearance::Dark => gpui_kit::component::ThemeMode::Dark,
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
        // The main button of a panel, such as "Restore". A custom variant is only a tint of its colour.
        kit.button_primary = palette.accent.into();
        kit.button_primary_foreground = palette.on_accent.into();
        kit.button_primary_hover = palette.accent_hover.into();
        kit.button_primary_active = palette.accent_pressed.into();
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

    /// Returns the settings of the user.
    pub fn settings(&self) -> ThemeSettings {
        self.settings
    }

    /// Returns the theme that shows now.
    pub fn variant(&self) -> &'static ThemeVariant {
        self.variant
    }

    /// Returns the colours to draw with.
    pub fn palette(&self) -> &'static Palette {
        &self.variant.palette
    }

    /// Returns the font families to draw with. A Typewriter Paper theme has the fonts that the
    /// user selects.
    pub fn fonts(&self) -> ThemeFonts {
        if self.has_paper_fonts() {
            self.font_preview.unwrap_or(self.settings.paper_fonts)
        } else {
            self.variant.fonts
        }
    }

    /// Shows the paper fonts `fonts` without saving them, or the saved fonts again for `None`,
    /// and draws all the windows again.
    pub fn preview_fonts(fonts: Option<ThemeFonts>, cx: &mut App) {
        let theme = cx.global_mut::<Theme>();
        if theme.font_preview != fonts {
            theme.font_preview = fonts;
            cx.refresh_windows();
        }
    }

    /// Returns `true` when the theme that shows is a Typewriter Paper theme, thus it has the
    /// fonts that the user selects.
    pub fn has_paper_fonts(&self) -> bool {
        self.variant.fonts == PAPER_FONTS
    }

    /// Returns the texture over the backgrounds, or `None` for flat colours.
    pub fn texture(&self) -> Option<Texture> {
        self.variant.texture
    }

    /// Returns `true` when the side peek has a background a little different from the page.
    pub fn side_peek_tinted(&self) -> bool {
        self.settings.side_peek_tinted
    }

    /// The background of the side peek. The tinted background is the colour of the sidebar:
    /// a little darker than the page in most light themes, and a little lighter in most dark
    /// themes.
    pub fn side_peek_background(&self) -> Rgba {
        let palette = self.palette();
        if self.settings.side_peek_tinted {
            palette.bg_chrome
        } else {
            palette.bg_base
        }
    }

    /// Returns the zoom of the app: 1.0 is 100%.
    pub fn zoom(&self) -> f32 {
        self.settings.zoom
    }

    /// Returns the size of a rem at the zoom of the app. The main window gives it to GPUI, thus
    /// each size in rems follows the zoom.
    pub fn rem_size(&self) -> Pixels {
        REM_SIZE * self.settings.zoom
    }

    /// Returns `size` in pixels at the zoom of the app, for the parts that take pixels, such as
    /// the width of a menu or a size in a calculation.
    pub fn to_px(&self, size: Rems) -> Pixels {
        size.to_pixels(self.rem_size())
    }

    /// Returns the zoom `steps` levels of `ZOOM_LEVELS` from the zoom now. At the first or the
    /// last level, it stays.
    pub fn zoom_step(&self, steps: isize) -> f32 {
        let now = ZOOM_LEVELS
            .iter()
            .position(|level| *level >= self.settings.zoom)
            .unwrap_or(ZOOM_LEVELS.len() - 1);
        ZOOM_LEVELS[now.saturating_add_signed(steps).min(ZOOM_LEVELS.len() - 1)]
    }

    /// Sets the zoom, and draws all the windows again. Returns `true` when it changed.
    pub fn set_zoom(zoom: f32, cx: &mut App) -> bool {
        let theme = cx.global_mut::<Theme>();
        if theme.settings.zoom == zoom {
            return false;
        }
        theme.settings.zoom = zoom;
        cx.refresh_windows();
        true
    }

    /// Returns `true` when the theme that shows is dark.
    pub fn is_dark(&self) -> bool {
        self.variant.appearance == Appearance::Dark
    }
}
