//! What: This file is responsible for the drawing of the editor view. It puts the list of the
//! blocks, the scrollbar, the fades, and the menus in one element.
//! Why: the view has many parts, and each frame must draw them in the same order. The menus and
//! the full view must draw over the list.
//! How: `render` gives the element the keys of the editor and the text style of the blocks. The
//! GPUI `list` asks the view for each item on the screen. A canvas after the list gives the
//! estimated heights back, scrolls an item onto the screen, drops the web views of the rows that
//! left, and gives the text input of macOS to the view.

use super::*;

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.look_at_marks(window, cx);
        // The list must measure the rows whose text changed before it lays out.
        self.measure_typed();
        // The menu opens at the "/" in the layout of the last frame.
        let slash_menu = self.slash_menu(window, cx);
        let link_menu = self.link_menu(window, cx);
        // It finds the matches again after an edit, thus it comes before the rows.
        let find_bar = self.find_bar(cx);
        let format_toolbar = self.format_toolbar(window, cx);
        let link_field = self.link_field(window, cx);
        let full_view = self.full_view(window, cx);
        self.drag_scroll(window, cx);
        let drop_line = self.drop_line(window, cx);
        let table_drop = self.table_drop_view(window, cx);
        // The list asks for the blocks on the screen again in this frame.
        self.layouts.borrow_mut().clear();
        self.caret_place.set(None);
        // The document can have changed, thus the first row of a table finds its table again.
        self.table_of_rows.set(None);
        self.selected_blocks = self.selected_range(cx);
        self.selected_cells = self
            .selection
            .and_then(|selection| CellRange::of(self.note.read(cx).document(), selection));
        // The list holds its state while it asks for the items, thus the view reads it here.
        self.top = self.list.logical_scroll_top();
        self.list_width = self.list.viewport_bounds().size.width;
        let view = cx.entity();
        let focus = self.focus.clone();
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let background = (self.background)(theme);
        let fonts = theme.fonts();
        // The theme can have changed since the last render.
        self.title
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        div()
            .id("editor")
            .key_context({
                // While blocks are selected, the keys that move them also work.
                let mut context = KeyContext::default();
                context.add(INPUT_CONTEXT);
                if self.block_selection.is_some() {
                    context.add(BLOCK_SELECTION_CONTEXT);
                }
                if self.artifacts.full.is_some() {
                    context.add(FULL_VIEW_CONTEXT);
                }
                context
            })
            .track_focus(&self.focus)
            .map(|this| Self::listen_keys(this, cx))
            .map(|this| Self::listen_format_keys(this, cx))
            .map(|this| Self::follow_block_drag(this, cx))
            .map(|this| Self::follow_table_drag(this, cx))
            .map(|this| Self::follow_block_resize(this, cx))
            .map(|this| Self::listen_full_view(this, cx))
            .map(|this| Self::follow_text_drag(this, cx))
            .on_mouse_move(cx.listener(|this, event, _, cx| this.follow_margin_drag(event, cx)))
            // A pointer that leaves the editor hides the controls of its table. The drag edge of
            // a column blocks the hover of all that is behind it, thus on an edge the pointer is
            // in the editor with no hover, and the edge must stay for the press.
            // shortcut: a pointer that jumps from an edge out of the editor in one move leaves
            // the controls until it comes back. Track the hover of the edges if that shows.
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                let inside = this
                    .list
                    .viewport_bounds()
                    .contains(&window.mouse_position());
                if !hovered && !inside {
                    this.hover_table(None, None, cx);
                }
            }))
            .relative()
            .size_full()
            // The text style of the blocks. The items inherit it.
            .font_family(fonts.body)
            .text_size(TEXT_BODY)
            .line_height(LINE_BODY)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            .child(
                // `processor` lets the list call `item` on this view when it lays out.
                list(
                    self.list.clone(),
                    cx.processor(|this, index: usize, window, cx| this.item(index, window, cx)),
                )
                .size_full(),
            )
            // A canvas lays out after the list, which is before it in the tree, thus here the
            // list has its width of this frame.
            .child({
                let list = self.list.clone();
                let estimates_for = self.estimates_for.clone();
                let reveal = self.reveal.clone();
                let (scroll_to, layouts) = (self.scroll_to.clone(), self.layouts.clone());
                let caret_place = self.caret_place.clone();
                let pages = self.artifacts.pages.clone();
                canvas(
                    move |_, window, _| {
                        Self::keep_estimates(&list, &estimates_for, window);
                        let moved = reveal.get().is_some();
                        Self::reveal_measured(&list, &reveal, caret_place.get(), window);
                        Self::scroll_to_match(&list, &scroll_to, &layouts, moved, window);
                        // A page whose row left the screen drops its web view.
                        pages.sweep();
                    },
                    // The text input of macOS sends the typed text to this view while it has
                    // the focus.
                    move |bounds, (), window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                    },
                )
                .absolute()
                .size_0()
            })
            .child(scroll_fades(&self.list, background))
            // As the scrollbars of macOS, it shows while the page scrolls.
            .child(Scrollbar::vertical(&self.list))
            .children(full_view)
            .children(drop_line)
            .children(table_drop)
            .children(find_bar)
            .children(slash_menu)
            .children(link_menu)
            .children(format_toolbar)
            .children(link_field)
            .children(self.block_menu_view(cx))
            .children(self.fill_menu_view(cx))
            .test_support()
    }
}
