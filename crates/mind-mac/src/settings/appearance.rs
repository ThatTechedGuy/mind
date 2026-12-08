//! What: the Appearance tab of the settings: light, dark, or the same as macOS, and the
//! background of the side peek.
//! Why: the user selects how the app looks here.
//! How: three cards, each a small picture of the app in a theme. A click applies the theme.
//! A switch gives the side peek a background a little different from the page, or not.

use gpui_kit::{
    AnyElement, App, Div, TestSupportExt as _, Window, component::switch::Switch, div, prelude::*,
    px, relative,
};

use crate::theme::{DARK, LIGHT, Palette, TEXT_SMALL, TEXT_UI, Theme, ThemeChoice, WEIGHT_MEDIUM};

/// The width of the picture in a card, inside its 2 px border.
const PICTURE_WIDTH: f32 = 156.;

/// The cards, in the order that they show: the choice, the element id, and the label.
const CARDS: [(ThemeChoice, &str, &str); 3] = [
    (ThemeChoice::Light, "theme-light", "Light"),
    (ThemeChoice::Dark, "theme-dark", "Dark"),
    (ThemeChoice::System, "theme-system", "System"),
];

/// The Appearance tab.
#[derive(IntoElement)]
pub struct Appearance;

impl RenderOnce for Appearance {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let current = theme.choice();
        let tinted = theme.side_peek_tinted();
        super::tab_body("Appearance", palette)
            .child(div().pt(px(20.)).child("Theme"))
            .child(
                div()
                    .text_size(TEXT_SMALL)
                    .text_color(palette.content_secondary)
                    .child("Choose how Mind looks on this Mac."),
            )
            .child(
                div()
                    .pt(px(16.))
                    .flex()
                    // `flex_wrap` moves a card to the next row when the panel is too narrow.
                    .flex_wrap()
                    .gap(px(16.))
                    .children(CARDS.map(|(choice, id, label)| {
                        card(choice, id, label, choice == current, palette)
                    })),
            )
            .child(
                div()
                    .pt(px(28.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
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
                            .checked(tinted)
                            .color(palette.accent)
                            .on_click(|checked, _, cx| Theme::set_side_peek_tinted(*checked, cx)),
                    ),
            )
    }
}

/// One card: the picture of a theme and its label. A selected card has a blue border.
fn card(
    choice: ThemeChoice,
    id: &'static str,
    label: &'static str,
    selected: bool,
    palette: &'static Palette,
) -> impl IntoElement {
    let border = if selected {
        palette.accent
    } else {
        palette.border_primary
    };
    div()
        .id(id)
        // A group lets the picture and the label change when the pointer is anywhere on the card.
        .group(id)
        .flex()
        .flex_col()
        .gap(px(8.))
        .cursor_pointer()
        // `move` copies `choice` into the closure, because the closure runs after this function.
        .on_click(move |_, window, cx| Theme::apply(choice, window, cx))
        .child(
            div()
                // A pressed state needs an id, as each element that keeps state does.
                .id("picture")
                .w(px(PICTURE_WIDTH + 4.))
                .h(px(104.))
                .rounded(px(8.))
                .overflow_hidden()
                .border_2()
                .border_color(border)
                // On every card, also the selected one, as on the settings tabs: GPUI tracks
                // hover only on an element with a hover style.
                .group_hover(id, |style| {
                    style.border_color(if selected {
                        palette.accent
                    } else {
                        palette.content_tertiary
                    })
                })
                // While the mouse button is down, the border turns blue: the card is about
                // to be selected.
                .group_active(id, |style| style.border_color(palette.accent_pressed))
                .child(picture(choice)),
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

/// The picture of a theme. The system picture is the light picture on the left half and the
/// dark picture on the right half.
fn picture(choice: ThemeChoice) -> AnyElement {
    match choice {
        ThemeChoice::Light => small_app(&LIGHT).into_any_element(),
        ThemeChoice::Dark => small_app(&DARK).into_any_element(),
        ThemeChoice::System => div()
            .size_full()
            .flex()
            .child(
                div()
                    .w_1_2()
                    .h_full()
                    .overflow_hidden()
                    .child(small_app(&LIGHT)),
            )
            .child(
                div()
                    .w_1_2()
                    .h_full()
                    .overflow_hidden()
                    // Moves the dark picture left by one half, thus this half shows its right half.
                    .child(small_app(&DARK).ml(px(-PICTURE_WIDTH / 2.))),
            )
            .into_any_element(),
    }
}

/// A small picture of the app in one palette: a sidebar with rows and a page with text lines.
fn small_app(palette: &Palette) -> Div {
    // A rounded bar, as wide as `width` of its parent, in place of a line of text.
    let line = |height: f32, width: f32, colour| {
        div()
            .h(px(height))
            .w(relative(width))
            .rounded_full()
            .bg(colour)
    };
    div()
        .flex_none()
        .w(px(PICTURE_WIDTH))
        .h_full()
        .flex()
        .bg(palette.bg_base)
        .child(
            div()
                .w(px(44.))
                .h_full()
                .flex()
                .flex_col()
                .gap(px(5.))
                .px(px(8.))
                .pt(px(18.))
                .bg(palette.bg_chrome)
                .border_r_1()
                .border_color(palette.divider)
                .children([0.8, 0.6, 0.7].map(|width| line(3., width, palette.content_tertiary))),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(12.))
                .pt(px(20.))
                .child(line(6., 0.6, palette.content_primary))
                .children([0.9, 0.75, 0.85].map(|width| line(3., width, palette.content_tertiary))),
        )
}
