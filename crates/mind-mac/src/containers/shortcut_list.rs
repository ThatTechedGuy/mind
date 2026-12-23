//! What: This file is responsible for the list of the keyboard shortcuts, which Help → Keyboard Shortcuts
//! opens.
//! Why: a user finds a shortcut in one place, and does not look through the menus.
//! How: the list comes from `commands::shortcuts`, which also makes the key bindings. Thus a new shortcut
//! shows here with no more work. The rows are in groups, in the order of that list.

use gpui_kit::{
    Context, Keystroke, ScrollHandle, TestSupportExt as _, Window, component::kbd::Kbd, div,
    prelude::*,
};

use crate::{
    app::commands::shortcuts,
    components::{
        controls::{modal_panel, section_header},
        scroll_fades::scroll_fades,
    },
    containers::panel::{panel_backdrop, panel_header},
    theme::{ROW_HEIGHT, SPACE, SPACE_L, Theme},
};

/// The list of the shortcuts.
#[derive(Default)]
pub struct ShortcutList {
    /// The scroll position of the list.
    scroll: ScrollHandle,
}

impl Render for ShortcutList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let mut group = "";
        let mut rows = Vec::new();
        for (index, shortcut) in shortcuts().into_iter().enumerate() {
            if shortcut.group != group {
                group = shortcut.group;
                rows.push(section_header(group, palette).pt(SPACE).into_any_element());
            }
            let keys = shortcut.keys.last().map(|keys| {
                let keys = Keystroke::parse(keys).expect("the keys of a shortcut are correct");
                (Kbd::format(&keys), Kbd::new(keys))
            });
            let (name, keys) = keys.unzip();
            let label = format!("{}, {}", shortcut.label, name.unwrap_or_default());
            rows.push(
                div()
                    .id(("shortcut", index as u64))
                    .min_h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(SPACE_L)
                    .child(div().min_w_0().child(shortcut.label))
                    .children(keys)
                    .test_support()
                    .aria_label(label)
                    .into_any_element(),
            );
        }
        panel_backdrop("shortcuts-backdrop", palette).child(
            modal_panel("shortcuts", palette)
                .flex_col()
                .child(panel_header(
                    "Keyboard Shortcuts",
                    "shortcuts-close",
                    palette,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .child(
                            div()
                                .id("shortcut-rows")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .px(SPACE)
                                .pb(SPACE_L)
                                .children(rows),
                        )
                        .child(scroll_fades(&self.scroll, palette.bg_elevated)),
                )
                .test_support(),
        )
    }
}
