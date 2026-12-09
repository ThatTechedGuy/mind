//! What: the small controls that many views share: the pointer states of a control, a button
//! with only an icon, a button of a bar, the icon of a menu item, and the "Move to trash" item.
//! Why: each view drew these parts itself, and the copies went out of step: the bar of the
//! selected Library rows had a grey "Move to trash", while the menus had a red one. One copy
//! of each part keeps all the views the same.
//! How: functions that return GPUI elements in the colours of the theme. A command that deletes
//! is red in all of them: a menu item with `danger`, which takes the red that `Theme::apply`
//! gives GPUI Kit, and a button with `destructive`, which takes the same `RED`.

use gpui_kit::{
    App, ClickEvent, Div, Stateful, Window,
    assets::IconName,
    component::{
        Icon,
        button::{Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _},
        menu::PopupMenuItem,
    },
    div,
    prelude::*,
};

use crate::theme::{
    CONTROL_HEIGHT, ICON_SIZE, Palette, RADIUS_SMALL, RED, SPACE, SPACE_XS, TEXT_BODY, Theme,
};

/// The pointer states of a control: a pointer cursor, the hover fill with primary text, and
/// the pressed fill. All rows, tabs, and buttons that draw themselves use these states.
pub trait ControlStates: StatefulInteractiveElement + Styled {
    /// Adds the pointer states in the colours of `palette`.
    fn control_states(self, palette: &Palette) -> Self {
        let (hover, text, pressed) = (
            palette.bg_hover,
            palette.content_primary,
            palette.bg_pressed,
        );
        self.cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(text))
            .active(move |style| style.bg(pressed))
    }
}

impl<E: StatefulInteractiveElement + Styled> ControlStates for E {}

/// A square button with only an icon, such as × or +: `size` wide and high, with the icon in
/// grey at its centre.
pub fn icon_button(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    size: gpui_kit::Rems,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_SMALL)
        // An icon takes the text size of its parent as its size.
        .text_size(TEXT_BODY)
        .text_color(palette.content_secondary)
        .control_states(palette)
        .child(icon)
}

/// A button of a bar, such as the commands of the selected Library rows: an icon and a label,
/// as high as the tabs, in grey, with primary text on hover. Add `.custom(destructive(cx))` for
/// a command that deletes.
pub fn bar_button(id: &'static str, icon: IconName, label: &'static str, cx: &App) -> Button {
    let theme = Theme::global(cx);
    let palette = theme.palette();
    // The colours come from the variant, not from `text_color`: a text colour on the button
    // would win over the variant, and `destructive` could not make the button red.
    Button::new(id)
        .custom(
            control_variant(cx)
                .foreground(palette.content_secondary.into())
                .hover_foreground(palette.content_primary.into()),
        )
        .rounded(ButtonRounded::Size(theme.to_px(RADIUS_SMALL)))
        .icon(icon)
        .label(label)
        .h(CONTROL_HEIGHT)
        .px(SPACE)
        .gap(SPACE_XS)
}

/// The style of a button that deletes, such as "Move to trash": red text and icon, also on
/// hover, with the fills of the other buttons. Use it with `Button::custom`.
pub fn destructive(cx: &App) -> ButtonCustomVariant {
    control_variant(cx).foreground(RED.into())
}

/// A clear button with the hover and pressed fills of the theme.
fn control_variant(cx: &App) -> ButtonCustomVariant {
    let palette = Theme::global(cx).palette();
    ButtonCustomVariant::new(cx)
        .hover(palette.bg_hover.into())
        .active(palette.bg_pressed.into())
}

/// An icon of a menu item: all of the same size, in the grey of the icons, as in Notion.
pub fn menu_icon(name: IconName, palette: &Palette) -> Icon {
    Icon::new(name)
        .size(ICON_SIZE)
        .text_color(palette.content_secondary)
}

/// The "Move to trash" item of a menu. It is red, as each command that deletes.
pub fn trash_item(
    palette: &Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::new("Move to trash")
        .icon(menu_icon(IconName::Trash, palette))
        .danger()
        .on_click(on_click)
}
