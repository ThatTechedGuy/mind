//! What: the fonts part of the Appearance tab: a menu for each font of the Typewriter Paper
//! themes, a switch for the sidebar font, and a reset button.
//! Why: only the Typewriter Paper themes let the user pick fonts, thus this part shows only
//! while one of them shows.
//! How: free functions that make the rows. A pick gives the new theme settings to the
//! `on_change` of the theme cards, through `theme_cards::change`.

use gpui_kit::{
    Context, DismissEvent, Div, Window,
    component::{
        Sizable as _,
        button::Button,
        menu::{PopupMenu, PopupMenuItem},
        switch::Switch,
    },
    div,
    prelude::*,
};

use crate::{
    components::{
        page_filters,
        popup_side::{Align, dropdown},
    },
    theme::{
        FONT_CHOICES, PAPER_FONTS, Palette, SPACE_L, SPACE_XL, TEXT_SMALL, Theme, ThemeFonts,
        ThemeSettings, font_label,
    },
};

use crate::components::{OnPick, theme_cards::change};

/// The fonts of the Typewriter Paper themes: a menu for each font, a switch for the font of
/// the sidebar, and a button that gives back the default fonts.
pub(crate) fn paper_fonts_section(
    fonts: ThemeFonts,
    palette: &'static Palette,
    on_change: &OnPick<ThemeSettings>,
) -> Div {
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
                        .on_click({
                            let on_change = on_change.clone();
                            move |_, window, cx| {
                                change(&on_change, window, cx, |edited| {
                                    edited.paper_fonts = PAPER_FONTS;
                                });
                            }
                        }),
                ),
        )
        .child(font_row(
            on_change,
            "paper-font-ui",
            "App font",
            fonts.ui,
            |fonts, font| {
                fonts.ui = font;
            },
        ))
        .child(font_row(
            on_change,
            "paper-font-body",
            "Page text font",
            fonts.body,
            |fonts, font| fonts.body = font,
        ))
        .child(font_row(
            on_change,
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
                    .on_click({
                        let on_change = on_change.clone();
                        move |checked, window, cx| {
                            let on = *checked;
                            change(&on_change, window, cx, |edited| {
                                edited.paper_fonts.system_sidebar = on;
                            });
                        }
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
    on_change: &OnPick<ThemeSettings>,
    id: &'static str,
    label: &'static str,
    current: &'static str,
    set: fn(&mut ThemeFonts, &'static str),
) -> Div {
    let on_change = on_change.clone();
    let menu = move |menu: PopupMenu, _: &mut Window, cx: &mut Context<PopupMenu>| {
        cx.subscribe_self(|_, _: &DismissEvent, cx| Theme::preview_fonts(None, cx))
            .detach();
        FONT_CHOICES
            .into_iter()
            .fold(page_filters::menu(menu, cx), |menu, font| {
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
                    .on_click({
                        let on_change = on_change.clone();
                        move |_, window, cx| {
                            change(&on_change, window, cx, |edited| {
                                set(&mut edited.paper_fonts, font);
                            });
                        }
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
