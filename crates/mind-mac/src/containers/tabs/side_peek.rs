//! What: This file is responsible for the side peek. The side peek is a panel on the right of the
//! tabs area that shows a second note.
//! Why: as in Notion, the user reads or edits a note next to the open note, and does not lose
//! the place in the open note.
//! How: the tabs view keeps the note of the side peek as one more tab, which is not in the row
//! of tabs. The panel goes under the tabs and is half of the tabs area wide at first. The user
//! drags its left edge to change its width. The width is a part of the tabs area, thus it
//! stays in proportion when the window changes size. The side peek and the note next to it are
//! not narrower than 400 px. It shows the same editor view as a tab. Its bar has a button that
//! closes it, a button that shows its note in a new tab, and the path of its note. Esc
//! also closes it. Its background is a little different from the page, unless the user turns that
//! off in the settings.

use crate::theme::SIDE_PEEK_MIN_WIDTH;
use gpui_kit::{
    Axis, Context, DragMoveEvent, Pixels, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
        resizable::HandleEdge,
    },
    div,
    prelude::*,
    px, relative,
};
use mind_core::{Page, PageId};

use super::{Tab, TabsView};
use crate::{
    components::{
        breadcrumb::Breadcrumb,
        resize_edge::{dragged_size, resize_edge},
    },
    theme::{CONTROL_HEIGHT, SPACE_M, SPACE_XS, TOP_BAR_HEIGHT, Theme},
};

/// The part of the tabs area that the side peek takes before the user drags its edge.
pub(super) const DEFAULT_SHARE: f32 = 0.5;

/// The value that a drag of the edge of the side peek carries.
pub(super) struct ResizeSidePeek;

impl TabsView {
    /// Shows `page` in the side peek. It takes the place of the note that the side peek shows.
    pub fn open_in_side_peek(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let id = page.id();
        // The note stays where the user left it.
        if self.peek_of(id).is_some() {
            return;
        }
        let loading = self.load(id, Self::peek_of, Theme::side_peek_background, window, cx);
        // The new value drops the earlier load of the side peek, which stops.
        self.peek = Some(Tab {
            page: Some(page),
            _loading: Some(loading),
            ..Tab::default()
        });
        self.refresh_paths(cx);
        cx.notify();
    }

    /// Shows the note of tab `index` in the side peek, in the place of the note that the side
    /// peek shows, and closes the tab.
    pub(super) fn move_to_side_peek(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only a tab with a note moves. A tab with no note stays open.
        if self.tabs[index].page.is_none() {
            return;
        }
        if let Some(page) = self.close(index, cx).page {
            // The side peek has its own background, thus it gets a new view of the note.
            self.open_in_side_peek(page, window, cx);
        }
    }

    /// Closes the side peek, as Esc does. Returns `false` when no side peek is open, thus Esc
    /// can go on to other views.
    pub fn close_side_peek_on_escape(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.peek.is_some();
        self.close_side_peek(cx);
        open
    }

    /// Closes the side peek.
    pub(super) fn close_side_peek(&mut self, cx: &mut Context<Self>) {
        self.peek = None;
        cx.notify();
    }

    /// Shows the note of the side peek in a new tab, thus the active tab keeps its note, and
    /// closes the side peek.
    fn open_side_peek_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.peek.take().and_then(|peek| peek.page) else {
            return;
        };
        self.open_in_new_tab(page, window, cx);
    }

    /// Sets the width of the side peek from a drag of its edge. `event` comes from the element
    /// that holds the note and the side peek.
    pub(super) fn resize_side_peek(
        &mut self,
        event: &DragMoveEvent<ResizeSidePeek>,
        cx: &mut Context<Self>,
    ) {
        let area = event.bounds.size.width;
        let min = Theme::global(cx).to_px(SIDE_PEEK_MIN_WIDTH);
        let width = dragged_size(Axis::Horizontal, HandleEdge::Leading, event)
            .min(area - min)
            .max(min);
        self.peek_share = width / area;
        cx.notify();
    }

    /// Returns the side peek when it shows the note `id`.
    pub(super) fn peek_of(&mut self, id: PageId) -> Option<&mut Tab> {
        self.peek
            .as_mut()
            .filter(|peek| peek.page.as_ref().is_some_and(|page| page.id() == id))
    }

    /// The panel of the side peek, when it is open. The window shows `width` of it.
    pub(super) fn side_peek(
        &self,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let peek = self.peek.as_ref()?;
        // A page of the path opens in the side peek, thus the open note stays.
        let on_open = Self::on_open_in_path(Self::open_in_side_peek, cx);
        let theme = Theme::global(cx);
        let buttons = SPACE_M * 2. + (CONTROL_HEIGHT + SPACE_XS) * 2.;
        Some(
            div()
                .id("side-peek")
                .relative()
                .flex_none()
                .w(relative(self.peek_share))
                .min_w(SIDE_PEEK_MIN_WIDTH)
                .h_full()
                .flex()
                .flex_col()
                .bg(theme.side_peek_background())
                .child(
                    div()
                        .flex_none()
                        .h(TOP_BAR_HEIGHT)
                        .px(SPACE_M)
                        .flex()
                        .items_center()
                        .gap(SPACE_XS)
                        .child(
                            Button::new("close-side-peek")
                                .ghost()
                                .small()
                                .icon(IconName::ChevronsRight)
                                .tooltip("Close")
                                .on_click(cx.listener(|this, _, _, cx| this.close_side_peek(cx))),
                        )
                        .child(
                            Button::new("open-side-peek-full")
                                .ghost()
                                .small()
                                .icon(IconName::Maximize2)
                                .tooltip("Open in new tab")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_side_peek_full(window, cx);
                                })),
                        )
                        .child(Breadcrumb {
                            path: peek.path.clone(),
                            room: (width - theme.to_px(buttons)).max(px(0.)),
                            on_open,
                        }),
                )
                // The database answers in about a millisecond, thus a loading note shows nothing.
                .child(div().flex_1().min_h_0().children(peek.editor.clone()))
                // The edge draws the line between the note and the side peek. It is the last
                // child, thus it is on top of the bar and the note.
                .child(resize_edge(
                    "side-peek-edge",
                    Axis::Horizontal,
                    HandleEdge::Leading,
                    ResizeSidePeek,
                ))
                .test_support(),
        )
    }
}
