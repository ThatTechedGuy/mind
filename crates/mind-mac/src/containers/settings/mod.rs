//! What: This file is responsible for the settings screen. It opens over the window, as in Notion.
//! Why: the user changes how Mind works here, such as the theme.
//! How: a view that the main window makes when the settings open and drops when they close.
//! `assistants` has the state of the tab for the access of the assistants, and `sync` the state of the tab
//! of sync.
//! It keeps the open tab, thus a click on a tab draws the panel again at once.
//! A click outside the panel or on its close button closes it.

mod assistants;
mod sync;

use crate::theme::{SETTINGS_TAB_LIST_SHARE, SETTINGS_TAB_LIST_WIDTH};
use gpui_kit::{
    AnyElement, Context, Entity, ScrollHandle, Subscription, TestSupportExt as _, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    div,
    prelude::*,
    relative,
};
use std::rc::Rc;

use crate::{
    components::{
        controls::{modal_panel, nav_row, section_header},
        profile_form::ProfileForm,
        scroll_fades::scroll_fades,
        theme_cards::ThemeCards,
    },
    containers::panel::{panel_backdrop, panel_close},
    services::{alert, library::Library, preferences::Preferences, sync::Syncing},
    theme::{Palette, SPACE, SPACE_2XS, SPACE_M, Theme},
};

use assistants::AssistantsTab;
use sync::SyncTab;

/// The settings screen. It opens on the first tab.
pub struct Settings {
    open_tab: Tab,
    /// The scroll position of the open tab. When the window is short, the tab scrolls.
    scroll: ScrollHandle,
    /// The name of the user, as the Profile tab edits it.
    name: Entity<InputState>,
    assistants: Entity<AssistantsTab>,
    sync: Entity<SyncTab>,
    /// The listener that saves each change of the name.
    _name_edits: Subscription,
}

impl Settings {
    /// Makes the settings of the app with the notes of `library` and their sync `sync`, open on `tab`, and
    /// loads the name of the user into the Profile tab.
    pub fn new(
        library: Entity<Library>,
        sync: Entity<Syncing>,
        tab: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let people = library.read(cx).people_service().clone();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Your name"));
        let me = people.me();
        // `spawn_in` gives the task the window, which the input needs to show the name.
        cx.spawn_in(window, async move |this, cx| match me.await {
            Ok(me) => {
                let _ = this.update_in(cx, |this, window, cx| {
                    // The user can type before the database answers. Then the typed name stays.
                    this.name.update(cx, |input, cx| {
                        if input.value().is_empty() && !me.name().is_empty() {
                            input.set_value(me.name().to_owned(), window, cx);
                        }
                    });
                });
            }
            Err(error) => eprintln!("mind: the profile did not load: {error}"),
        })
        .detach();
        // The database does the writes in the order that they come, thus the last name stays.
        let name_edits = cx.subscribe(&name, move |_, input, event, cx| {
            if let InputEvent::Change = event {
                // The label of the field shows the new name.
                cx.notify();
                let saved = people.set_my_name(&input.read(cx).value());
                cx.spawn(async move |_, cx| {
                    if let Err(error) = saved.await {
                        cx.update(|cx| alert::show("Mind could not save your name", &error, cx));
                    }
                })
                .detach();
            }
        });
        Self {
            open_tab: tab,
            scroll: ScrollHandle::new(),
            name,
            assistants: cx.new(|cx| AssistantsTab::new(library.clone(), window, cx)),
            sync: cx.new(|cx| SyncTab::new(sync, library, window, cx)),
            _name_edits: name_edits,
        }
    }
}

/// A tab of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// The name of the user.
    #[default]
    Profile,
    /// The theme and the fonts.
    Appearance,
    /// The access of the assistants.
    Assistants,
    /// The sync of the notes with other Macs.
    Sync,
}

/// The tabs, in the order that they show: the tab, the element id, the label, and the icon.
const TABS: &[(Tab, &str, &str, IconName)] = &[
    (Tab::Profile, "tab-profile", "Profile", IconName::CircleUser),
    (
        Tab::Appearance,
        "tab-appearance",
        "Appearance",
        IconName::Palette,
    ),
    (
        Tab::Assistants,
        "tab-assistants",
        "Assistants",
        IconName::Bot,
    ),
    (Tab::Sync, "tab-sync", "Sync", IconName::Cloud),
];

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let content: AnyElement = match self.open_tab {
            Tab::Profile => ProfileForm {
                name: self.name.clone(),
            }
            .into_any_element(),
            Tab::Assistants => self.assistants.clone().into_any_element(),
            Tab::Sync => self.sync.clone().into_any_element(),
            // A component never saves, thus this view applies and saves each change.
            Tab::Appearance => ThemeCards {
                on_change: Rc::new(|settings, window, cx| {
                    Theme::apply(settings, window.appearance(), cx);
                    Preferences::save(cx);
                }),
            }
            .into_any_element(),
        };
        panel_backdrop("settings-backdrop", palette).child(
            modal_panel("settings", palette)
                .flex_row()
                .child(self.tab_list(palette, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .child(
                            div()
                                // An element that scrolls must have an id.
                                .id("settings-tab-body")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .child(content),
                        )
                        .child(scroll_fades(&self.scroll, palette.bg_elevated))
                        .child(
                            panel_close("settings-close", palette)
                                .absolute()
                                .top(SPACE_M)
                                .right(SPACE_M),
                        ),
                )
                .test_support(),
        )
    }
}

impl Settings {
    /// The list of tabs on the left. A click on a tab opens it.
    fn tab_list(&self, palette: &'static Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .w(SETTINGS_TAB_LIST_WIDTH)
            // At a large zoom in a small window, the open tab needs the space more than its list.
            .max_w(relative(SETTINGS_TAB_LIST_SHARE))
            .h_full()
            .flex()
            .flex_col()
            .gap(SPACE_2XS)
            .px(SPACE)
            .pt(SPACE_M)
            .bg(palette.bg_chrome)
            .child(section_header("Settings", palette))
            .children(TABS.iter().map(|&(tab, id, label, icon)| {
                let selected = tab == self.open_tab;
                // The row keeps the hover style of `nav_row` also when it is selected, where it
                // changes nothing. GPUI tracks hover only on an element with a hover style. A
                // row that had none while selected keeps a stale "hovered" look when it is
                // deselected.
                // `notify` tells GPUI that this view changed and must draw again.
                nav_row(
                    id,
                    icon,
                    label,
                    palette,
                    cx.listener(move |this, _, _, cx| {
                        this.open_tab = tab;
                        cx.notify();
                    }),
                )
                .when(selected, |this| {
                    this.bg(palette.bg_hover)
                        .text_color(palette.content_primary)
                })
            }))
    }
}
