//! What: This file is responsible for drawing the sidebar. It draws the "Search", "Create page",
//! and "Library" rows, the two sections of notes, and the "Trash" and "Settings" rows. While sync is on,
//! the "Settings" row has the sync icon at its right end.
//! Why: the places and the sizes of the parts are in one file, thus a change to the look of the
//! sidebar does not touch its state.
//! How: the `Render` of the sidebar. One list has the rows of the two sections with their headers,
//! and draws only the rows on the screen, thus many notes and many favourites stay fast. When the
//! rows do not fit, a scrollbar shows while the pointer is on the list. A line separates the list
//! from the settings row. The rows fade out at the top and at the bottom of the list while more
//! rows are past that edge. The box of the list and the settings row follows the drag of a page or
//! of a favourite, and the drop line shows over the list.

use std::{ops::Range, rc::Rc};

use gpui_kit::{
    Context, TestSupportExt as _, Window,
    assets::IconName,
    component::scroll::{Scrollbar, ScrollbarMode},
    div,
    prelude::*,
    uniform_list,
};

use super::{Section, Sidebar, SidebarEvent, items::Items};
use crate::{
    app::commands::{OpenSettings, OpenSync, OpenTrash},
    components::{
        LIBRARY_ICON,
        controls::nav_row,
        scroll_fades::scroll_fades,
        sidebar_parts::{GUTTER, bottom_line, search_box},
        sync_status::SyncIcon,
    },
    services::sync::SyncShown,
    theme::{
        BORDER, ROW_HEIGHT, SPACE, SPACE_2XS, SPACE_XS, TAB_BAR_HEIGHT, TOP_BAR_HEIGHT, Theme,
    },
};

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.scroll_page_drag(window, cx);
        let theme = *Theme::global(cx);
        let palette = theme.palette();
        let font = theme.fonts().sidebar();
        // The theme can have changed since the last render.
        if let Some(rename) = &self.rename {
            rename
                .input
                .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        }
        div()
            .id("sidebar")
            // The main window gives the sidebar its width.
            .size_full()
            .flex()
            .flex_col()
            .font_family(font)
            .bg(palette.bg_chrome)
            // The "Create page" row is in the middle of the height of the bar of the note,
            // under the tabs, thus its text is on one line with the title in the bar.
            .pt(TAB_BAR_HEIGHT + (TOP_BAR_HEIGHT - ROW_HEIGHT) / 2.)
            .px(GUTTER)
            .pb(SPACE)
            .child(search_box(
                palette,
                cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::Search)),
            ))
            .child(nav_row(
                "create-page",
                IconName::SquarePen,
                "Create page",
                palette,
                cx.listener(|sidebar, _, _, cx| {
                    sidebar.create_page(None, Section::Private, cx);
                }),
            ))
            .child(
                nav_row(
                    "open-library",
                    LIBRARY_ICON,
                    "Library",
                    palette,
                    cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::OpenLibrary)),
                )
                // Space between this row and the header below it.
                .mb(SPACE),
            )
            .child(
                Self::follow_page_drag(div(), cx)
                    // The box takes all the free height, and it can be shorter than its rows.
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.list(window, cx))
                    .child(
                        nav_row(
                            "open-trash",
                            IconName::Trash,
                            "Trash",
                            palette,
                            |_, window, cx| {
                                window.dispatch_action(Box::new(OpenTrash), cx);
                            },
                        )
                        // Space between the line at the bottom of the list and this row.
                        .mt(SPACE_XS),
                    )
                    .child(
                        // The icon is over the row, thus a click on it does not reach the row.
                        div()
                            .relative()
                            .child(nav_row(
                                "open-settings",
                                IconName::Settings,
                                "Settings",
                                palette,
                                |_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx),
                            ))
                            .children(self.sync_icon(cx).map(|icon| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right(SPACE)
                                    .flex()
                                    .items_center()
                                    .child(icon)
                            })),
                    ),
            )
            // Lets the tests find this element by its id. In the app, it does nothing.
            .test_support()
    }
}

impl Sidebar {
    /// The sync icon at the right end of the "Settings" row, while sync is on, with a dot when changes met. A
    /// click opens the Sync tab.
    fn sync_icon(&self, cx: &Context<Self>) -> Option<SyncIcon> {
        let SyncShown::On(state) = self.sync.read(cx).shown() else {
            return None;
        };
        Some(SyncIcon {
            state: state.clone(),
            met: self.library.read(cx).changes_met().len(),
            on_click: Rc::new(|window, cx| window.dispatch_action(Box::new(OpenSync), cx)),
        })
    }

    /// The list of the two sections, with its fades, its bottom line, its scrollbar, and the drop
    /// line of a drag.
    fn list(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *Theme::global(cx);
        let palette = theme.palette();
        // The box takes all the free height. `min_h_0` lets it be shorter than its rows.
        // `relative` lets the scrollbar sit on top of the list. The box goes into the right
        // padding of the sidebar, thus the scrollbar is at the edge of the sidebar and not on the
        // rows.
        div()
            .flex_1()
            .min_h_0()
            .mr(-GUTTER)
            .relative()
            .child(
                // `processor` lets the list call `items` on this view when it draws.
                uniform_list(
                    "pages",
                    Items::new(self.library.read(cx)).count(),
                    cx.processor(|this, range: Range<usize>, _, cx| this.items(range, cx)),
                )
                .track_scroll(&self.scroll)
                .size_full()
                // Keeps the rows where they were before the box moved right.
                .pr(GUTTER)
                // Space after the last row, thus it does not touch the line.
                .pb(GUTTER),
            )
            // The fades go across the full sidebar, also into its padding on the left.
            .child(scroll_fades(&self.scroll, palette.bg_chrome).left(-GUTTER))
            .child(bottom_line(palette))
            .children(self.drop_view(window, cx))
            // As in Notion, the scrollbar shows only while the pointer is on the list,
            // and only when the rows do not fit.
            .child(
                Scrollbar::vertical(&self.scroll)
                    .mode(ScrollbarMode::Hover)
                    // The track fills the gutter. The thumb gets wider on hover, but
                    // stays in the gutter.
                    .styles(|styles| {
                        let (gutter, wide, border) = (
                            theme.to_px(GUTTER),
                            theme.to_px(GUTTER - BORDER * 2.),
                            theme.to_px(BORDER),
                        );
                        styles
                            .track(|track| track.width(gutter))
                            .thumb(|thumb| {
                                thumb
                                    .width(theme.to_px(SPACE_XS))
                                    .inset(theme.to_px(SPACE_2XS))
                            })
                            .thumb_hover(|thumb| thumb.width(wide).inset(border))
                            .thumb_active(|thumb| thumb.width(wide).inset(border))
                    }),
            )
    }
}
