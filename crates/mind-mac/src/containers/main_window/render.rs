//! What: This file is responsible for drawing the main window. It has the sidebar on the left, the
//! tabs on the right, and the button that hides the sidebar. The search window, the open panel, and
//! the Undo bar are over them.
//! Why: the drawing has its own reasons to change, apart from the state and the commands.
//! How: the `Render` of `MainWindow`. It gives each action and the drag of the edge of the sidebar
//! to a method in `commands`. The texture of the theme comes last, over all the app.

use std::rc::Rc;

use gpui_kit::{
    Axis, Window,
    assets::IconName,
    component::{
        FocusTrapElement as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        resizable::HandleEdge,
    },
    div,
    prelude::*,
};

use super::{MainWindow, ResizeSidebar};
use crate::{
    app::commands::{CloseWindow, Minimize, NewWindow, PANEL_CONTEXT, ToggleSidebar, ZoomWindow},
    components::{resize_edge::resize_edge, undo_toast::UndoToast},
    theme::{SIDEBAR_BUTTON_X, TAB_BAR_HEIGHT, TEXT_UI, Texture, Theme},
};

// GPUI calls `render` each time the view must draw again. It returns a tree of elements.
impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let texture = theme.texture();
        // Each size of the app is in rems, thus the rem of the zoom scales all of it.
        window.set_rem_size(theme.rem_size());
        let root = div()
            .id("main-window")
            .track_focus(&self.focus)
            .when(self.panel.is_some(), |root| root.key_context(PANEL_CONTEXT))
            // `cx.listener` connects a command to a method of this view.
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::open_sync))
            .on_action(cx.listener(Self::close_panel))
            .on_action(cx.listener(Self::open_trash))
            .on_action(cx.listener(Self::open_page_history))
            .on_action(cx.listener(Self::open_page_at))
            .on_action(cx.listener(Self::show_shortcuts))
            .on_action(cx.listener(|this, _: &NewWindow, _, cx| this.open_window(None, cx)))
            .on_action(cx.listener(Self::rename_note))
            .on_action(cx.listener(Self::close_side_peek))
            .on_action(cx.listener(Self::new_tab))
            .on_action(cx.listener(Self::reopen_closed_tab))
            .on_action(cx.listener(Self::find_page))
            .on_action(cx.listener(Self::find_in_page))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .relative()
            .size_full()
            .flex()
            .flex_row()
            // The UI font of the theme at the UI text size. The parts below inherit them.
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .text_color(palette.content_primary)
            .bg(palette.bg_base)
            .on_drag_move(cx.listener(|this, event, _, cx| this.resize_sidebar(event, cx)))
            .when(self.sidebar_open, |this| {
                this.child(
                    div()
                        .relative()
                        .flex_none()
                        .w(self.sidebar_width)
                        .h_full()
                        .child(self.sidebar.clone())
                        .child(resize_edge(
                            "sidebar-edge",
                            Axis::Horizontal,
                            HandleEdge::Trailing,
                            ResizeSidebar,
                        )),
                )
            })
            .child(self.tabs.clone())
            .child(
                // Next to the window buttons, in the middle of the height of the tab bar.
                div()
                    .absolute()
                    .top_0()
                    .left(SIDEBAR_BUTTON_X)
                    .h(TAB_BAR_HEIGHT)
                    .flex()
                    .items_center()
                    // A click on the button must not also reach the tab bar under it, which
                    // moves the window.
                    .occlude()
                    .child(
                        Button::new("toggle-sidebar")
                            .ghost()
                            .small()
                            .icon(IconName::PanelLeft)
                            .tooltip(if self.sidebar_open {
                                "Hide sidebar"
                            } else {
                                "Show sidebar"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                    ),
            );
        root.children(self.search.as_ref().map(|(search, _)| search.clone()))
            .children(self.panel.as_ref().map(|panel| {
                div()
                    .absolute()
                    .inset_0()
                    .focus_trap("panel", &panel.focus)
                    .child(panel.view.clone())
            }))
            .children(self.undo.as_ref().map(|(message, _)| {
                let this = cx.entity().downgrade();
                UndoToast {
                    message: message.clone(),
                    on_undo: Rc::new(move |_, cx| {
                        let _ = this.update(cx, |this, cx| this.undo_step(cx));
                    }),
                }
            }))
            // The texture of the theme comes last, thus it draws over all the app.
            .children(texture.map(Texture::overlay))
    }
}
