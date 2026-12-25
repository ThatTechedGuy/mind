//! What: This file is responsible for the small controls that many views share. They are: the
//! pointer states of a control, a button with only an icon, a button of a bar, the icon of a menu
//! item, the "Page history" and "Move to trash" items, a checkbox, a row that does one thing, the
//! frame of a floating panel, the panel of a modal, the box of a text field, the header of a
//! section, a part that shows on hover, the focus ring, and a text with a button that copies it.
//! Why: each view drew these parts itself, and the copies went out of step: the bar of the
//! selected Library rows had a grey "Move to trash", while the menus had a red one. One copy
//! of each part keeps all the views the same.
//! How: functions that return GPUI elements in the colours of the theme. A command that deletes
//! is red in all of them: a menu item with `danger`, which takes the red that `Theme::apply`
//! gives GPUI Kit, and a button with `destructive`, which takes the same `RED`.

use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, MouseButton, Role, SharedString, Stateful,
    TestSupportExt as _, Toggled, Window,
    assets::IconName,
    component::{
        Icon,
        button::{Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _},
        clipboard::Clipboard,
        menu::PopupMenuItem,
    },
    div,
    prelude::*,
    relative,
};

use crate::{
    components::OnClick,
    theme::{
        BORDER, CODE_FONT, CONTROL_HEIGHT, ICON_SIZE, MODAL_HEIGHT, MODAL_WIDTH, Palette,
        RADIUS_CHECKBOX, RADIUS_LARGE, RADIUS_SMALL, RED, ROW_HEIGHT, SPACE, SPACE_IN_BORDER,
        SPACE_M, SPACE_XS, TEXT_BODY, TEXT_SMALL, Theme, WEIGHT_MEDIUM, modal_shadow,
    },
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

/// A part that shows only while the pointer is in its hover group, such as the `…` button of a
/// row. It is clear, not hidden, thus it keeps its place and the pointer finds it there.
pub trait ShowOnHover: InteractiveElement + Styled {
    /// Makes the part clear, and opaque while the pointer is in `group`.
    fn show_on_hover(self, group: impl Into<SharedString>) -> Self {
        self.opacity(0.)
            .group_hover(group, |style| style.opacity(1.))
    }
}

impl<E: InteractiveElement + Styled> ShowOnHover for E {}

/// The ring around the part with the keys, such as a cell. It is over the part and takes no room, thus
/// the part does not move. The caller rounds its corners as the corners of the part.
pub fn focus_ring(palette: &Palette) -> Div {
    div()
        .absolute()
        .inset_0()
        .border_2()
        .border_color(palette.focus_ring)
}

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

/// The style of one button of a row where the user picks one value, such as the kind of storage. The picked one
/// has the fill of a picked row, and the others have grey text. Use it with `Button::custom`.
pub fn segment(picked: bool, cx: &App) -> ButtonCustomVariant {
    let palette = Theme::global(cx).palette();
    let text = match picked {
        true => palette.content_primary,
        false => palette.content_secondary,
    };
    control_variant(cx)
        .color(palette.border_primary.into())
        .foreground(text.into())
        .active(palette.sidebar_selected.into())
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

/// The "Page history" item of a menu.
pub fn history_item(
    palette: &Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::new("Page history")
        .icon(menu_icon(IconName::Clock, palette))
        .on_click(on_click)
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

/// A checkbox: `Some(checked)`, or `None` when only some of the rows are checked. A clear box
/// shows only while the pointer is on `group`, unless `shown`. A click calls `on_toggle`, and
/// does not reach the row under it. With no `on_toggle`, the box only shows its state.
pub fn checkbox(
    id: impl Into<ElementId>,
    state: Option<bool>,
    shown: bool,
    group: SharedString,
    palette: &Palette,
    on_toggle: Option<OnClick>,
) -> AnyElement {
    let (mark, toggled) = match state {
        Some(true) => (Some(IconName::Check), Toggled::True),
        Some(false) => (None, Toggled::False),
        None => (Some(IconName::Minus), Toggled::Mixed),
    };
    div()
        .id(id)
        .flex_none()
        .size(ICON_SIZE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_CHECKBOX)
        .map(|this| match mark {
            // As in Notion, a checked box has the accent fill, with a mark in the colour for text on it.
            Some(_) => this.bg(palette.accent).text_color(palette.on_accent),
            None => this
                .border(BORDER)
                .border_color(palette.content_tertiary)
                .hover(|style| style.bg(palette.bg_hover)),
        })
        // A clear box, not a hidden one, keeps its place, thus the title does not move.
        .when(!shown && mark.is_none(), |this| this.show_on_hover(group))
        .when_some(on_toggle, |this, on_toggle| {
            this.cursor_pointer().on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_toggle(window, cx);
            })
        })
        // An icon takes the text size of its parent as its size.
        .children(mark.map(|mark| div().text_size(TEXT_SMALL).child(mark)))
        .test_support()
        .role(Role::CheckBox)
        .aria_toggled(toggled)
        .into_any_element()
}

/// The frame of a panel that floats over the page, such as the slash menu or the format
/// toolbar: round corners, the raised fill, a thin line, and a shadow. The text under the panel
/// does not get the clicks on it. The caller adds its own size, layout, and mouse-down handler.
pub fn floating_panel(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .rounded(RADIUS_LARGE)
        .bg(palette.bg_elevated)
        .border(BORDER)
        .border_color(palette.divider)
        .shadow_md()
        .occlude()
}

/// The header of a section of a list, such as "Favourites" or "Today": small grey text in
/// medium weight, one row high.
pub fn section_header(label: &'static str, palette: &Palette) -> Div {
    div()
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .text_size(TEXT_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .child(label)
}

/// A row that does one thing, such as "Create page", "Library", or "Settings": an icon and a
/// label in medium weight, thus it stands out from the titles of the notes.
pub fn nav_row(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    palette: &'static Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement + Styled {
    div()
        .id(id)
        .h(ROW_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .control_states(palette)
        .on_click(on_click)
        // An icon takes the text size of its parent as its size. It keeps its size in a narrow row.
        .child(div().flex_none().text_size(TEXT_BODY).child(icon))
        .child(label)
        .test_support()
}

/// The panel of a modal, such as the search window or the settings: the size of a modal, round
/// corners, the raised fill, a thin line, and the shadow of a modal. In a small window, it gets
/// smaller to fit in the margin. A click in the panel does not reach the backdrop, which
/// closes it.
pub fn modal_panel(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .w(MODAL_WIDTH)
        .h(MODAL_HEIGHT)
        .max_w(relative(1.))
        .max_h(relative(1.))
        .flex()
        .rounded(RADIUS_LARGE)
        .overflow_hidden()
        .bg(palette.bg_elevated)
        .border(BORDER)
        .border_color(palette.divider)
        .shadow(modal_shadow())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// The box of a text field: a thin line with round corners, and its text one space in. The
/// caller adds its size and its fill.
pub fn field_box(id: impl Into<ElementId>, palette: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .px(SPACE_IN_BORDER)
        .flex()
        .items_center()
        .rounded(RADIUS_SMALL)
        .border(BORDER)
        .border_color(palette.border_primary)
}

/// A text to copy, such as a command, in `font-mono` in a field box, with a button that copies it. A long
/// text wraps, thus the user sees all of it. The tests find it by `id` and its text.
pub fn copy_field(id: &str, text: &str, palette: &Palette) -> impl IntoElement + Styled {
    field_box(SharedString::from(id.to_owned()), palette)
        .py(SPACE_XS)
        .gap(SPACE_M)
        .bg(palette.bg_base)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(CODE_FONT)
                .text_size(TEXT_SMALL)
                .child(text.to_owned()),
        )
        .child(
            Clipboard::new(SharedString::from(format!("copy-{id}")))
                .value(text.to_owned())
                .tooltip("Copy"),
        )
        .test_support()
        .aria_label(text.to_owned())
}
