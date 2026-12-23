//! What: This file is responsible for drawing the tabs area. From top to bottom, it has the row of
//! tabs, the bar of the open note, and the note. The side peek is on the right of the note.
//! Why: the drawing has its own reasons to change, apart from the state of the tabs.
//! How: it puts the parts from `bars` and `side_peek` around the view of the note or of the
//! Library. It keeps no state and changes nothing.

use super::*;

impl Render for TabsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let (bar_width, peek_width) = self.bar_widths(window, cx);
        let tab = &self.tabs[self.active];
        let content = div().id("page-content").flex_1().min_h_0();
        let content = if let Some(screen) = &tab.library_screen {
            content.child(screen.clone())
        } else if let Some(database) = &tab.database {
            content.child(database.clone())
        } else if let Some(wait) = self.database_wait(tab, cx) {
            content.child(wait)
        } else {
            match (&tab.page, &tab.editor) {
                (_, Some(editor)) => content.child(editor.clone()),
                // The database answers in about a millisecond, thus a loading note shows nothing.
                (Some(_), None) => content,
                (None, None) => content
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(TEXT_BODY)
                    .text_color(palette.content_tertiary)
                    .child("No page is open"),
            }
        };
        div()
            .id("page")
            .flex_1()
            // Lets the page get narrower than its content when the window is small.
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.bg_base)
            .child(self.tab_bar(cx))
            // Under the tabs: the open note on the left, and the side peek on the right.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    // The drag of the edge of the side peek. The row and the side peek have the
                    // same right edge.
                    .on_drag_move(cx.listener(|this, event, _, cx| {
                        this.resize_side_peek(event, cx);
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(self.page_bar(bar_width, cx))
                            .child(content.test_support()),
                    )
                    .children(self.side_peek(peek_width, cx)),
            )
            .test_support()
    }
}
