//! What: This file is responsible for the Assistants tab of the settings. The tab has the access of the
//! assistants, the pages in which they can write, and the text that adds Mind to an assistant.
//! Why: an AI assistant can change all the notes. The user decides here what it can do.
//! How: a component. A pick gives the new access to `on_change`, and the settings save it. The search field
//! finds a page to allow. The setup is one command for each assistant, with a button that copies it: Mind
//! does not change the files of the assistants.

use std::{collections::BTreeSet, rc::Rc};

use gpui_kit::{
    AnyElement, App, Div, Entity, SharedString, TestSupportExt as _, Window,
    assets::IconName,
    base::input::InputState,
    component::{clipboard::Clipboard, switch::Switch},
    div,
    prelude::*,
};
use mind_core::{Access, AccessMode, PageId};

use crate::{
    components::{
        OnClick, OnPick,
        controls::{field_box, icon_button},
        option_row::option_row,
        settings_tab::{setting_label, setting_row, settings_tab},
    },
    theme::{
        CODE_FONT, CONTROL_HEIGHT, ICON_BUTTON, Palette, ROW_HEIGHT, SPACE, SPACE_L, SPACE_M,
        SPACE_XL, SPACE_XS, TEXT_SMALL, Theme,
    },
};

/// The modes, in the order that they show: the mode, the element id, the label, and the hint.
const MODES: [(AccessMode, &str, &str, &str); 3] = [
    (
        AccessMode::OnlyRead,
        "assistants-only-read",
        "Only read",
        "They change nothing.",
    ),
    (
        AccessMode::Ask,
        "assistants-ask",
        "Ask before each change",
        "Mind must be open.",
    ),
    (
        AccessMode::Free,
        "assistants-free",
        "Change freely",
        "You can undo the last change.",
    ),
];

/// A page and its title.
pub type NamedPage = (PageId, SharedString);

/// The Assistants tab.
#[derive(IntoElement)]
pub struct AssistantsForm {
    /// The access now.
    pub access: Access,
    /// The allowed pages.
    pub pages: Vec<NamedPage>,
    /// The field that finds a page to allow.
    pub search: Entity<InputState>,
    /// The pages that match the text of the field.
    pub found: Vec<NamedPage>,
    /// Each assistant with the command that adds Mind to it.
    pub setup: Vec<(&'static str, String)>,
    /// Gets the new access.
    pub on_change: OnPick<Access>,
}

impl RenderOnce for AssistantsForm {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let limited = self.access.pages.is_some();
        settings_tab("Assistants", palette)
            .child(
                setting_label(
                    "Access",
                    "What AI assistants, such as Claude Code and Amp, can do with your notes.",
                    palette,
                )
                .pt(SPACE_XL),
            )
            .child(
                div()
                    .pt(SPACE)
                    .children(MODES.map(|mode| self.mode_row(mode, palette))),
            )
            .child(setting_row(
                "Only some pages",
                "Assistants write only in the pages that you pick, and in the pages inside them.",
                palette,
                Switch::new("assistants-limited")
                    .checked(limited)
                    .color(palette.accent)
                    .on_click({
                        let change = self.changed(|access| {
                            access.pages = match access.pages {
                                Some(_) => None,
                                None => Some(BTreeSet::new()),
                            };
                        });
                        move |_, window, cx| change(window, cx)
                    }),
            ))
            .when(limited, |this| this.child(self.pages(palette, cx)))
            .child(
                setting_label(
                    "Add Mind to an assistant",
                    "Run the command of your assistant in Terminal, one time.",
                    palette,
                )
                .pt(SPACE_XL),
            )
            .children(
                self.setup
                    .iter()
                    .map(|(name, command)| setup_row(name, command, palette)),
            )
    }
}

impl AssistantsForm {
    /// A callback that gives the access with `change` in it to the settings.
    fn changed(&self, change: impl Fn(&mut Access) + 'static) -> OnClick {
        let (access, on_change) = (self.access.clone(), self.on_change.clone());
        Rc::new(move |window, cx| {
            let mut access = access.clone();
            change(&mut access);
            on_change(access, window, cx);
        })
    }

    /// The row of one mode.
    fn mode_row(
        &self,
        (mode, id, label, hint): (AccessMode, &'static str, &'static str, &'static str),
        palette: &Palette,
    ) -> AnyElement {
        let picked = self.access.mode == mode;
        let change = self.changed(move |access| access.mode = mode);
        let hint = div()
            .text_size(TEXT_SMALL)
            .text_color(palette.content_secondary)
            .child(hint);
        // In a small window with a large zoom, the hint goes below the label.
        let text = div().min_w_0().flex().flex_wrap().items_center();
        let text = text.gap_x(SPACE).child(label).child(hint);
        option_row(id, text, false, picked, palette)
            .h_auto()
            .min_h(ROW_HEIGHT)
            .on_click(move |_, window, cx| change(window, cx))
            .test_support()
            .aria_label(label)
            .aria_selected(picked)
            .into_any_element()
    }

    /// The allowed pages, and the field that adds one.
    fn pages(&self, palette: &Palette, cx: &App) -> Div {
        let allowed = self.pages.iter().enumerate().map(|(index, (id, title))| {
            let id = *id;
            let remove = self.changed(move |access| {
                if let Some(pages) = &mut access.pages {
                    pages.remove(&id);
                }
            });
            div()
                .id(("assistants-page", index as u64))
                .h(ROW_HEIGHT)
                .px(SPACE)
                .flex()
                .items_center()
                .justify_between()
                .child(div().min_w_0().truncate().child(title.clone()))
                .child(
                    icon_button(
                        ("assistants-page-remove", index as u64),
                        IconName::X,
                        ICON_BUTTON,
                        palette,
                    )
                    .on_click(move |_, window, cx| remove(window, cx))
                    .test_support()
                    .aria_label("Do not let assistants write here"),
                )
                .test_support()
                .aria_label(title.clone())
        });
        let found = self.found.iter().enumerate().map(|(index, (id, title))| {
            let id = *id;
            let add = self.changed(move |access| {
                access.pages.get_or_insert_default().insert(id);
            });
            option_row(
                ("assistants-found", index as u64),
                div().min_w_0().truncate().child(title.clone()),
                false,
                false,
                palette,
            )
            .on_click(move |_, window, cx| add(window, cx))
            .test_support()
            .aria_label(title.clone())
        });
        let nothing = self.access.pages.as_ref().is_some_and(BTreeSet::is_empty);
        div()
            .pt(SPACE)
            .children(allowed)
            .when(nothing, |this| {
                this.child(
                    div()
                        .px(SPACE)
                        .text_color(palette.content_secondary)
                        .child("Assistants cannot write until you add a page."),
                )
            })
            .child(
                field_box("assistants-search", palette)
                    .mt(SPACE)
                    .h(CONTROL_HEIGHT)
                    .bg(palette.bg_base)
                    .child(self.search.clone())
                    .test_support()
                    .aria_label(self.search.read(cx).value()),
            )
            .children(found)
    }
}

/// The command that adds Mind to the assistant `name`, with a button that copies it.
fn setup_row(name: &'static str, command: &str, palette: &Palette) -> Div {
    div().pt(SPACE_L).child(name).child(
        field_box(name, palette)
            .mt(SPACE_XS)
            .py(SPACE_XS)
            .gap(SPACE_M)
            .bg(palette.bg_base)
            .child(
                // A long path wraps, thus the user sees all of the command.
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(CODE_FONT)
                    .text_size(TEXT_SMALL)
                    .child(command.to_owned()),
            )
            .child(
                Clipboard::new(SharedString::from(format!("copy-{name}")))
                    .value(command.to_owned())
                    .tooltip("Copy"),
            )
            .test_support()
            .aria_label(command.to_owned()),
    )
}
