//! What: the theme of the app: the light or dark palette that the user selects, and the
//! colours, sizes, and text styles that all the views draw with.
//! Why: one copy of each value keeps all the views the same and makes a change easy.
//! How: `palette`, `spacing`, and `typography` hold the values as constants, and this module
//! gives all of them one path, `crate::theme`. A global `Theme` points to the active palette.

mod palette;
mod spacing;
mod typography;

pub use palette::*;
pub use spacing::*;
pub use typography::*;

use gpui_kit::{App, Global, Rgba, Window, WindowAppearance};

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
