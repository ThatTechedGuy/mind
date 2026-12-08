//! What: the Appearance tab of the settings: the mode (light, dark, or the same as macOS), the
//! theme of each mode, the random theme, the background of the side peek, and the
//! fonts of the Typewriter Paper themes.
//! Why: the user selects how the app looks here.
//! How: cards, each a small picture of the app in a theme. A click changes the theme settings,
//! applies them, and saves them in the preferences file. A switch picks random themes at each
//! start, and a button picks them now. A switch gives the side peek a background a little
//! different from the page, or not. While a Typewriter Paper theme shows, a menu for each of
//! its fonts, a switch for the sidebar font, and a reset button show.

use gpui_kit::{
    AnyElement, App, Context, DismissEvent, Div, Pixels, SharedString, TestSupportExt as _, Window,
    component::{
        Sizable as _,
        button::Button,
        menu::{PopupMenu, PopupMenuItem},
        switch::Switch,
    },
    div,
    prelude::*,
    px, relative,
};

use crate::{
    components::{
        page_filters,
        popup_side::{Align, dropdown},
        settings_tab::settings_tab,
    },
    services::preferences::Preferences,
    theme::{
        Appearance, FONT_CHOICES, PAPER_FONTS, Palette, RADIUS_LARGE, SPACE, SPACE_L, SPACE_M,
        SPACE_XL, SPACE_XS, TEXT_SMALL, TEXT_UI, THEMES, Texture, Theme, ThemeFonts, ThemeMode,
        ThemeSettings, ThemeVariant, WEIGHT_MEDIUM, font_label,
    },
};

// The picture is a small drawing of the app, thus its sizes are its own and not those of the
// app. Its spaces come from the spacing scale.

/// The width of the picture in a card, inside its border.
const PICTURE_WIDTH: Pixels = px(156.);

/// The width of the border of a picture.
const PICTURE_BORDER: Pixels = px(2.);

/// The height of a card picture, with its border.
const PICTURE_HEIGHT: Pixels = px(104.);

/// The width of the sidebar in the picture.
const SMALL_SIDEBAR_WIDTH: Pixels = px(44.);

/// The height of a line of text in the picture, and of its title.
const SMALL_TEXT: Pixels = px(3.);
const SMALL_TITLE: Pixels = px(6.);

/// The mode cards, in the order that they show: the mode, the element id, and the label.
const MODES: [(ThemeMode, &str, &str); 3] = [
    (ThemeMode::Light, "theme-light", "Light"),
    (ThemeMode::Dark, "theme-dark", "Dark"),
    (ThemeMode::System, "theme-system", "System"),
];

/// The Appearance tab.
#[derive(IntoElement)]
pub struct ThemeCards;

impl RenderOnce for ThemeCards {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let settings = theme.settings();
        // The saved fonts, not a preview: a label that changes width would move the open menu.
        let paper_fonts = theme.has_paper_fonts().then_some(settings.paper_fonts);
        settings_tab("Appearance", palette)
            .child(section(
                "Mode",
                "Choose how Mind looks on this Mac.",
                palette,
                MODES.map(|(mode, id, label)| {
                    card(
                        id.into(),
                        label,
                        mode_picture(mode, settings),
                        mode == settings.mode,
                        palette,
                        move |edited| edited.mode = mode,
                    )
                }),
            ))
            .child(themes_section(Appearance::Light, settings, palette))
            .child(themes_section(Appearance::Dark, settings, palette))
            .children(paper_fonts.map(|fonts| paper_fonts_section(fonts, palette)))
            .child(
                div()
                    .pt(SPACE_XL)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_L)
                    .child(
                        div().child("Random theme").child(
                            div()
                                .text_size(TEXT_SMALL)
                                .text_color(palette.content_secondary)
                                .child("Pick a new light theme and dark theme each time Mind starts."),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(SPACE_L)
                            .child(
                                div()
                                    .id("theme-shuffle")
                                    .px(SPACE)
                                    .py(SPACE_XS)
                                    .rounded(RADIUS_LARGE)
                                    .border_1()
                                    .border_color(palette.border_primary)
                                    .text_size(TEXT_SMALL)
                                    .cursor_pointer()
                                    .hover(|style| style.bg(palette.bg_hover))
                                    .active(|style| style.bg(palette.bg_pressed))
                                    .on_click(|_, window, cx| {
                                        change(window, cx, |edited| *edited = edited.shuffled());
                                    })
                                    .child("Shuffle now")
                                    .test_support(),
                            )
                            .child(
                                Switch::new("random-theme-switch")
                                    .checked(settings.random)
                                    .color(palette.accent)
                                    .on_click(|checked, window, cx| {
                                        let random = *checked;
                                        change(window, cx, |edited| edited.random = random);
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .pt(SPACE_XL)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_L)
                    .child(
                        div().child("Side peek background").child(
                            div()
                                .text_size(TEXT_SMALL)
                                .text_color(palette.content_secondary)
                                .child("Give the side peek a background a little different from the page."),
                        ),
                    )
                    .child(
                        Switch::new("side-peek-tint-switch")
                            .checked(settings.side_peek_tinted)
                            .color(palette.accent)
                            .on_click(|checked, window, cx| {
                                let tinted = *checked;
                                change(window, cx, |edited| edited.side_peek_tinted = tinted);
                            }),
                    ),
            )
    }
}

/// A titled row of cards, with a hint below the title.
fn section(
    title: &'static str,
    hint: &'static str,
    palette: &Palette,
    cards: impl IntoIterator<Item = impl IntoElement>,
) -> Div {
    div()
        .pt(SPACE_XL)
        .child(title)
        .child(
            div()
                .text_size(TEXT_SMALL)
                .text_color(palette.content_secondary)
                .child(hint),
        )
        .child(
            div()
                .pt(SPACE_L)
                .flex()
                // `flex_wrap` moves a card to the next row when the panel is too narrow.
                .flex_wrap()
                .gap(SPACE_L)
                .children(cards),
        )
}

/// The cards of all the themes of one appearance. A click selects the theme for its mode.
fn themes_section(
    appearance: Appearance,
    settings: ThemeSettings,
    palette: &'static Palette,
) -> Div {
    let (title, hint, selected) = match appearance {
        Appearance::Light => (
            "Light theme",
            "Mind uses it in light mode, and when macOS is light.",
            settings.light,
        ),
        Appearance::Dark => (
            "Dark theme",
            "Mind uses it in dark mode, and when macOS is dark.",
            settings.dark,
        ),
    };
    let cards = THEMES
        .into_iter()
        .filter(|theme| theme.appearance == appearance)
        .map(|theme| {
            card(
                format!("theme-{}", theme.id).into(),
                theme.name,
                small_app(theme).into_any_element(),
                theme.id == selected.id,
                palette,
                move |edited| select(edited, theme),
            )
        });
    section(title, hint, palette, cards)
}

/// Makes `theme` the theme of its mode. When the other mode shows, the mode of the theme
/// shows in its place, thus the user sees the theme at once. System mode stays.
fn select(settings: &mut ThemeSettings, theme: &'static ThemeVariant) {
    match theme.appearance {
        Appearance::Light => {
            settings.light = theme;
            if settings.mode == ThemeMode::Dark {
                settings.mode = ThemeMode::Light;
            }
        }
        Appearance::Dark => {
            settings.dark = theme;
            if settings.mode == ThemeMode::Light {
                settings.mode = ThemeMode::Dark;
            }
        }
    }
}

/// The fonts of the Typewriter Paper themes: a menu for each font, a switch for the font of
/// the sidebar, and a button that gives back the default fonts.
fn paper_fonts_section(fonts: ThemeFonts, palette: &'static Palette) -> Div {
    div()
        .pt(SPACE_XL)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(SPACE_L)
                .child(
                    div().child("Typewriter Paper fonts").child(
                        div()
                            .text_size(TEXT_SMALL)
                            .text_color(palette.content_secondary)
                            .child("The fonts of the Typewriter Paper themes."),
                    ),
                )
                .child(
                    Button::new("paper-fonts-reset")
                        .outline()
                        .small()
                        .label("Reset to default")
                        .on_click(|_, window, cx| {
                            change(window, cx, |edited| edited.paper_fonts = PAPER_FONTS);
                        }),
                ),
        )
        .child(font_row(
            "paper-font-ui",
            "App font",
            fonts.ui,
            |fonts, font| {
                fonts.ui = font;
            },
        ))
        .child(font_row(
            "paper-font-body",
            "Page text font",
            fonts.body,
            |fonts, font| fonts.body = font,
        ))
        .child(font_row(
            "paper-font-heading",
            "Title font",
            fonts.heading,
            |fonts, font| fonts.heading = font,
        ))
        .child(
            row("System font in the sidebar").child(
                Switch::new("paper-system-sidebar")
                    .checked(fonts.system_sidebar)
                    .color(palette.accent)
                    .on_click(|checked, window, cx| {
                        let on = *checked;
                        change(window, cx, |edited| edited.paper_fonts.system_sidebar = on);
                    }),
            ),
        )
}

/// A row with a label on the left and a control on the right.
fn row(label: &'static str) -> Div {
    div()
        .pt(SPACE_L)
        .flex()
        .items_center()
        .justify_between()
        .gap(SPACE_L)
        .child(label)
}

/// A row with a menu of `FONT_CHOICES`, each in its own font. The pointer on a font shows it in
/// the app at once, and a pick saves it in the paper fonts with `set`. A menu that closes with
/// no pick shows the saved fonts again.
fn font_row(
    id: &'static str,
    label: &'static str,
    current: &'static str,
    set: fn(&mut ThemeFonts, &'static str),
) -> Div {
    let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
        cx.subscribe_self(|_, _: &DismissEvent, cx| Theme::preview_fonts(None, cx))
            .detach();
        FONT_CHOICES
            .into_iter()
            .fold(page_filters::menu(menu), |menu, font| {
                menu.item(
                    PopupMenuItem::element(move |_, _| {
                        div()
                            .id(font)
                            .flex_1()
                            .font_family(font)
                            .on_hover(move |hovered, _, cx| {
                                if *hovered {
                                    let mut fonts = Theme::global(cx).settings().paper_fonts;
                                    set(&mut fonts, font);
                                    Theme::preview_fonts(Some(fonts), cx);
                                }
                            })
                            .child(font_label(font))
                    })
                    .checked(font == current)
                    .on_click(move |_, window, cx| {
                        change(window, cx, |edited| set(&mut edited.paper_fonts, font));
                    }),
                )
            })
    };
    let button = Button::new(id)
        .outline()
        .small()
        .label(font_label(current))
        .dropdown_caret(true);
    row(label).child(dropdown(id, button, Align::Right, menu))
}

/// Changes the theme settings, applies them, and saves them.
fn change(window: &Window, cx: &mut App, edit: impl FnOnce(&mut ThemeSettings)) {
    let mut settings = Theme::global(cx).settings();
    edit(&mut settings);
    Theme::apply(settings, window.appearance(), cx);
    Preferences::save(cx);
}

/// One card: a picture and its label. A selected card has a border in the accent colour.
fn card(
    id: SharedString,
    label: &'static str,
    picture: AnyElement,
    selected: bool,
    palette: &'static Palette,
    // `'static` because the click handler runs after this function returns.
    edit: impl Fn(&mut ThemeSettings) + 'static,
) -> impl IntoElement {
    let border = if selected {
        palette.accent
    } else {
        palette.border_primary
    };
    div()
        .id(id.clone())
        // A group lets the picture and the label change when the pointer is anywhere on the card.
        .group(id.clone())
        .flex()
        .flex_col()
        .gap(SPACE)
        .cursor_pointer()
        .on_click(move |_, window, cx| change(window, cx, &edit))
        .child(
            div()
                // A pressed state needs an id, as each element that keeps state does.
                .id("picture")
                // The picture and its border at each side.
                .w(PICTURE_WIDTH + PICTURE_BORDER * 2.)
                .h(PICTURE_HEIGHT)
                .rounded(RADIUS_LARGE)
                .overflow_hidden()
                .border_2()
                .border_color(border)
                // On every card, also the selected one, as on the settings tabs: GPUI tracks
                // hover only on an element with a hover style.
                .group_hover(id.clone(), |style| {
                    style.border_color(if selected {
                        palette.accent
                    } else {
                        palette.content_tertiary
                    })
                })
                // While the mouse button is down, the border takes the accent colour: the card
                // is about to be selected.
                .group_active(id.clone(), |style| {
                    style.border_color(palette.accent_pressed)
                })
                .child(picture),
        )
        .child(
            div()
                .text_size(TEXT_UI)
                .when(selected, |this| this.font_weight(WEIGHT_MEDIUM))
                .text_color(if selected {
                    palette.content_primary
                } else {
                    palette.content_secondary
                })
                .group_hover(id, |style| style.text_color(palette.content_primary))
                .child(label),
        )
        .test_support()
}

/// The picture of a mode: its theme. The system picture is the light theme on the left half
/// and the dark theme on the right half.
fn mode_picture(mode: ThemeMode, settings: ThemeSettings) -> AnyElement {
    let (light, dark) = (settings.light, settings.dark);
    match mode {
        ThemeMode::Light => small_app(light).into_any_element(),
        ThemeMode::Dark => small_app(dark).into_any_element(),
        ThemeMode::System => div()
            .size_full()
            .flex()
            .child(
                div()
                    .w_1_2()
                    .h_full()
                    .overflow_hidden()
                    .child(small_app(light)),
            )
            .child(
                div()
                    .w_1_2()
                    .h_full()
                    .overflow_hidden()
                    // Moves the dark picture left by one half, thus this half shows its right half.
                    .child(small_app(dark).ml(-PICTURE_WIDTH / 2.)),
            )
            .into_any_element(),
    }
}

/// A small picture of the app in one theme: a sidebar with rows and a page with text lines,
/// and the texture of the theme over them.
fn small_app(theme: &ThemeVariant) -> Div {
    let palette = &theme.palette;
    // A rounded bar, as wide as `width` of its parent, in place of a line of text.
    let line = |height: Pixels, width: f32, colour| {
        div().h(height).w(relative(width)).rounded_full().bg(colour)
    };
    div()
        .relative()
        .flex_none()
        .w(PICTURE_WIDTH)
        .h_full()
        .flex()
        .bg(palette.bg_base)
        .child(
            div()
                .w(SMALL_SIDEBAR_WIDTH)
                .h_full()
                .flex()
                .flex_col()
                .gap(SPACE_XS)
                .px(SPACE)
                .pt(SPACE_L)
                .bg(palette.bg_chrome)
                .border_r_1()
                .border_color(palette.divider)
                .children(
                    [0.8, 0.6, 0.7].map(|width| line(SMALL_TEXT, width, palette.content_tertiary)),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(SPACE_XS)
                .px(SPACE_M)
                .pt(SPACE_L)
                .child(line(SMALL_TITLE, 0.6, palette.content_primary))
                .children(
                    [0.9, 0.75, 0.85]
                        .map(|width| line(SMALL_TEXT, width, palette.content_tertiary)),
                ),
        )
        .children(theme.texture.map(Texture::overlay))
}
