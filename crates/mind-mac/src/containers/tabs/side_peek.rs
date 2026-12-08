//! What: the side peek: a panel on the right of the tabs area that shows a second note.
//! Why: as in Notion, the user reads or edits a note next to the open note, and does not lose
//! the place in the open note.
//! How: the tabs view keeps the note of the side peek as one more tab, which is not in the row
//! of tabs. The panel goes under the tabs and is half of the tabs area wide, but not narrower
//! than 400 px. It shows the same editor view as a tab. Its bar has a button that closes it,
//! and a button that shows its note in the active tab. Esc also closes it. Its background is
//! a little different from the page, unless the user turns that off in the settings.

use gpui_kit::{
    Context, Pixels, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, relative,
};
use mind_core::{Page, PageId};

use super::{Tab, TabsView};
use crate::theme::{SPACE_M, SPACE_XS, TOP_BAR_HEIGHT, Theme};

/// The narrowest that the side peek gets.
const MIN_WIDTH: Pixels = px(400.);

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
        cx.notify();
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

    /// Shows the note of the side peek in the active tab, as a click on its row does, and
    /// closes the side peek.
    fn open_side_peek_full(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.peek.take().and_then(|peek| peek.page) else {
            return;
        };
        self.open(page, window, cx);
    }

    /// Returns the side peek when it shows the note `id`.
    pub(super) fn peek_of(&mut self, id: PageId) -> Option<&mut Tab> {
        self.peek
            .as_mut()
            .filter(|peek| peek.page.as_ref().is_some_and(|page| page.id() == id))
    }

    /// The panel of the side peek, when it is open.
    pub(super) fn side_peek(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let peek = self.peek.as_ref()?;
        let theme = Theme::global(cx);
        let palette = theme.palette();
        Some(
            div()
                .id("side-peek")
                .flex_none()
                .w(relative(0.5))
                .min_w(MIN_WIDTH)
                .h_full()
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(palette.divider)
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
                                .tooltip("Open as full page")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_side_peek_full(window, cx);
                                })),
                        ),
                )
                // The database answers in about a millisecond, thus a loading note shows nothing.
                .child(div().flex_1().min_h_0().children(peek.editor.clone()))
                .test_support(),
        )
    }
}
