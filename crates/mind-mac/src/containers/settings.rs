//! What: the settings screen. It opens over the window, as in Notion.
//! Why: the user changes how Mind works here, such as the theme.
//! How: a view that the main window makes when the settings open and drops when they close.
//! It keeps the open tab, thus a click on a tab draws the panel again at once.
//! A click outside the panel or on its close button closes it.

use gpui_kit::{
    AnyElement, Context, Entity, MouseButton, Pixels, ScrollHandle, Subscription,
    TestSupportExt as _, Window,
    assets::IconName,
    base::input::{InputEvent, InputState},
    div,
    prelude::*,
    px, relative,
};
use mind_core::PeopleService;

#[cfg(feature = "frame-meter")]
use crate::components::frame_meter_switch::FrameMeterSwitch;
use crate::{
    app::commands::CloseSettings,
    components::{profile_form::ProfileForm, scroll_fades::scroll_fades, theme_cards::ThemeCards},
    theme::{
        CONTROL_HEIGHT, MODAL_HEIGHT, MODAL_WIDTH, Palette, RADIUS_LARGE, RADIUS_SMALL, ROW_HEIGHT,
        SPACE, SPACE_2XS, SPACE_M, TEXT_BODY, TEXT_SMALL, TOP_BAR_HEIGHT, Theme, WEIGHT_MEDIUM,
        modal_shadow,
    },
};

/// The width of the list of tabs on the left of the settings.
const TAB_LIST_WIDTH: Pixels = px(220.);

/// The settings screen. It opens on the first tab.
pub struct Settings {
    open_tab: Tab,
    /// The scroll position of the open tab. When the window is short, the tab scrolls.
    scroll: ScrollHandle,
    /// The name of the user, as the Profile tab edits it.
    name: Entity<InputState>,
    /// Whether the frame meter is on. The main window keeps it up to date.
    #[cfg(feature = "frame-meter")]
    frame_meter_on: bool,
    /// The listener that saves each change of the name.
    _name_edits: Subscription,
}

impl Settings {
    /// Makes the settings, and loads the name of the user from `people` into the Profile tab.
    pub fn new(people: PeopleService, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
                cx.background_spawn(async move {
                    if let Err(error) = saved.await {
                        eprintln!("mind: the name was not saved: {error}");
                    }
                })
                .detach();
            }
        });
        Self {
            open_tab: Tab::default(),
            scroll: ScrollHandle::new(),
            name,
            #[cfg(feature = "frame-meter")]
            frame_meter_on: false,
            _name_edits: name_edits,
        }
    }

    /// Returns the settings with the switch of the frame meter in the state `on`.
    #[cfg(feature = "frame-meter")]
    pub fn with_frame_meter_on(mut self, on: bool) -> Self {
        self.frame_meter_on = on;
        self
    }

    /// Shows the new state of the frame meter on its switch.
    #[cfg(feature = "frame-meter")]
    pub fn set_frame_meter_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.frame_meter_on = on;
        cx.notify();
    }
}

/// A tab of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Profile,
    Appearance,
    #[cfg(feature = "frame-meter")]
    Diagnostics,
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
    #[cfg(feature = "frame-meter")]
    (
        Tab::Diagnostics,
        "tab-diagnostics",
        "Diagnostics",
        IconName::Cpu,
    ),
];

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let content: AnyElement = match self.open_tab {
            Tab::Profile => ProfileForm {
                name: self.name.clone(),
            }
            .into_any_element(),
            Tab::Appearance => ThemeCards.into_any_element(),
            #[cfg(feature = "frame-meter")]
            Tab::Diagnostics => FrameMeterSwitch {
                frame_meter_on: self.frame_meter_on,
            }
            .into_any_element(),
        };
        div()
            .id("settings-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.modal_backdrop)
            // The panel stays clear of the window buttons and the window edges.
            .p(TOP_BAR_HEIGHT)
            // Stops hover and clicks from reaching the window below.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.dispatch_action(Box::new(CloseSettings), cx);
            })
            .child(
                div()
                    .id("settings")
                    .w(MODAL_WIDTH)
                    .h(MODAL_HEIGHT)
                    // In a small window, the panel gets smaller to fit in the margin.
                    .max_w(relative(1.))
                    .max_h(relative(1.))
                    .flex()
                    .flex_row()
                    .rounded(RADIUS_LARGE)
                    .overflow_hidden()
                    .bg(palette.bg_elevated)
                    .border_1()
                    .border_color(palette.divider)
                    .shadow(modal_shadow())
                    // A click in the panel must not reach the backdrop, which closes it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                            .child(close_button(palette)),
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
            .w(TAB_LIST_WIDTH)
            .h_full()
            .flex()
            .flex_col()
            .gap(SPACE_2XS)
            .px(SPACE)
            .pt(SPACE_M)
            .bg(palette.bg_chrome)
            .child(
                div()
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .text_size(TEXT_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(palette.content_secondary)
                    .child("Settings"),
            )
            .children(TABS.iter().map(|&(tab, id, label, icon)| {
                let selected = tab == self.open_tab;
                div()
                    .id(id)
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .gap(SPACE)
                    .rounded(RADIUS_SMALL)
                    .font_weight(WEIGHT_MEDIUM)
                    .text_color(if selected {
                        palette.content_primary
                    } else {
                        palette.content_secondary
                    })
                    .when(selected, |this| this.bg(palette.bg_hover))
                    // Keep a hover style on every row, also the selected one, where it changes
                    // nothing. GPUI tracks hover only on an element with a hover style. A row that
                    // had none while selected keeps a stale "hovered" look when it is deselected.
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(palette.bg_hover)
                            .text_color(palette.content_primary)
                    })
                    .active(|style| style.bg(palette.bg_pressed))
                    // `notify` tells GPUI that this view changed and must draw again.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_tab = tab;
                        cx.notify();
                    }))
                    .child(div().text_size(TEXT_BODY).child(icon))
                    .child(label)
                    .test_support()
            }))
    }
}

/// The × button at the top right of the panel.
fn close_button(palette: &Palette) -> impl IntoElement {
    div()
        .id("settings-close")
        .absolute()
        .top(SPACE_M)
        .right(SPACE_M)
        .size(CONTROL_HEIGHT)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_SMALL)
        .text_size(TEXT_BODY)
        .text_color(palette.content_secondary)
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(palette.bg_hover)
                .text_color(palette.content_primary)
        })
        .active(|style| style.bg(palette.bg_pressed))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseSettings), cx))
        .child(IconName::Close)
        .test_support()
}
