//! What: the format toolbar: one button for each mark, such as Bold, the Link button, and the
//! button of the colour menu, above the selected text.
//! Why: as in Notion, the user gives the selected text a style with the mouse, and sees which
//! styles all of the text has. The editor keeps the state, thus this part only draws.
//! How: one `RenderOnce` type. It gets the marks that all of the selected text has, and a
//! callback for a click on a button. The buttons come from `Mark::ALL`. An active button has
//! the accent colour. A mouse down on the toolbar does not get to the text and does not move
//! the keyboard focus. Each button has the id `("format-button", index)`, its label is the
//! name of its mark, and it is "selected" while it is active. The Link button has the id
//! "format-link". The colour button has the id "format-colours", and it is "expanded" while the
//! colour menu is open. Each button has a tooltip with its name and the shortcut of its
//! command. The container gives the commands, thus the shortcuts come from the key bindings.

use gpui_kit::{
    Action, AnyView, App, Keystroke, MouseButton, SharedString, TestSupportExt as _, Window,
    assets::IconName,
    component::{kbd::Kbd, tooltip::Tooltip},
    div,
    prelude::*,
};
use mind_editor::{Mark, Marks};

use crate::{
    components::{OnClick, OnPick, controls::icon_button},
    theme::{BORDER, CONTROL_HEIGHT, FORMAT_TOOLBAR_HEIGHT, RADIUS_LARGE, SPACE_2XS, Theme},
};

/// The format toolbar.
#[derive(IntoElement)]
pub struct FormatToolbar {
    /// The marks that all of the selected text has. Their buttons are active.
    pub active: Marks,
    /// Gives the mark of the button that the user clicked.
    pub on_toggle: OnPick<Mark>,
    /// The command of the button of a mark. Its tooltip shows the shortcut of the command.
    pub mark_action: fn(Mark) -> Box<dyn Action>,
    /// The command of the Link button.
    pub link_action: Box<dyn Action>,
    /// Opens the link field.
    pub on_link: OnClick,
    /// True while the colour menu is open.
    pub colours_open: bool,
    /// Opens or closes the colour menu.
    pub on_colours: OnClick,
}

impl RenderOnce for FormatToolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let buttons = Mark::ALL.into_iter().enumerate().map(|(index, mark)| {
            let on_toggle = self.on_toggle.clone();
            let active = self.active.contains(mark);
            let (icon, title) = look(mark);
            let action = (self.mark_action)(mark);
            icon_button(
                ("format-button", index as u64),
                icon,
                CONTROL_HEIGHT,
                palette,
            )
            .when(active, |this| this.text_color(palette.accent))
            .on_click(move |_, window, cx| on_toggle(mark, window, cx))
            .tooltip(move |window, cx| tooltip(title, Some(action.as_ref()), window, cx))
            .test_support()
            .aria_label(mark.name())
            .aria_selected(active)
        });
        let on_link = self.on_link;
        let link_action = self.link_action;
        let link = icon_button("format-link", IconName::Link, CONTROL_HEIGHT, palette)
            .on_click(move |_, window, cx| on_link(window, cx))
            .tooltip(move |window, cx| tooltip("Link", Some(link_action.as_ref()), window, cx))
            .test_support()
            .aria_label("link");
        let on_colours = self.on_colours;
        let colours = icon_button("format-colours", IconName::Palette, CONTROL_HEIGHT, palette)
            .when(self.colours_open, |this| this.text_color(palette.accent))
            .on_click(move |_, window, cx| on_colours(window, cx))
            .tooltip(|window, cx| tooltip("Colour", None, window, cx))
            .test_support()
            .aria_label("colour")
            .aria_expanded(self.colours_open);
        div()
            .id("format-toolbar")
            .h(FORMAT_TOOLBAR_HEIGHT)
            .p(SPACE_2XS)
            .flex()
            .items_center()
            .rounded(RADIUS_LARGE)
            .bg(palette.bg_elevated)
            .border(BORDER)
            .border_color(palette.divider)
            .shadow_md()
            // The text under the toolbar must not get the click, and the text keeps the focus.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(buttons)
            .child(link)
            .child(colours)
            .test_support()
    }
}

/// The icon and the tooltip name of the button of `mark`.
pub(crate) fn look(mark: Mark) -> (IconName, &'static str) {
    match mark {
        Mark::Bold => (IconName::Bold, "Bold"),
        Mark::Italic => (IconName::Italic, "Italic"),
        Mark::Underline => (IconName::Underline, "Underline"),
        Mark::Strikethrough => (IconName::Strikethrough, "Strikethrough"),
        Mark::Code => (IconName::Code, "Code"),
    }
}

/// The tooltip of a button: its name, and the shortcut of `action` when it has one. Its label
/// is the same text, thus a test reads it.
fn tooltip(
    title: &'static str,
    action: Option<&dyn Action>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let key = action
        .and_then(|action| window.highest_precedence_binding_for_action(action))
        .and_then(|binding| {
            binding.keystrokes().first().map(|key| Keystroke {
                modifiers: *key.modifiers(),
                key: key.key().into(),
                key_char: None,
            })
        });
    let label: SharedString = match &key {
        Some(key) => format!("{title} {}", Kbd::format(key)).into(),
        None => title.into(),
    };
    Tooltip::element(move |_, _| {
        div()
            .id("format-tooltip")
            .child(title)
            .test_support()
            .aria_label(label.clone())
    })
    .key_binding(key.map(Kbd::new))
    .build(window, cx)
}
