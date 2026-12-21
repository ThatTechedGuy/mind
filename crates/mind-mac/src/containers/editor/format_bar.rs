//! What: This file is responsible for the format toolbar of the editor and its colour menu. It
//! decides where and when they show. It also handles what their buttons do.
//! Why: as in Notion, the toolbar shows above the selected text when a selection ends, thus
//! the user gives the text a style with the mouse. It must not cover the text, and it must not
//! take the keyboard focus from the text.
//! How: the toolbar shows while the text has the focus and a selection that is not empty, and
//! the mouse button is up. Typed text replaces the selection, a click puts a caret, and a
//! selection of whole blocks removes the selection, thus each of these hides it. It opens 8 px
//! above the top line of the selection, or below the bottom line when the space above is too
//! small, with `PopupSide` in the layouts of the last frame. Over the first rows of a table, it
//! opens above the column handles, thus they stay free. `mind_editor::format` gives the
//! active marks one time for each change of the selection or of the text. The colour menu
//! opens on the far side of the toolbar from the text, and the toolbar picks its side with the
//! height of both. The menu stays open only for the selection that opened it, until the text
//! changes. Thus a pick closes it, and Esc also closes it.

use std::cell::Cell;

use gpui_kit::{Anchor, Div, MouseUpEvent, Stateful, anchored, base::POPUP_PRIORITY, deferred};
use mind_editor::{Mark, Marks, format, table};

use super::*;
use crate::{
    app::commands,
    components::{
        OnClick, OnPick,
        colour_menu::ColourMenu,
        format_toolbar::FormatToolbar,
        popup_side::{Align, PopupSide},
    },
    theme::{
        BLOCK_HANDLE_WIDTH, CELL_PADDING, FORMAT_TOOLBAR_COLOURS_HEIGHT, FORMAT_TOOLBAR_HEIGHT,
        SPACE, SPACE_XS,
    },
};

/// The state of the format toolbar.
#[derive(Default)]
pub(super) struct FormatBar {
    /// True while the mouse button that put the caret is down: a drag can still change the
    /// selection.
    selecting: bool,
    /// The active marks of the last selection that the toolbar showed, until the text changes.
    /// `None` in the second part when no selected text can show styles.
    marks: Cell<Option<(Selection, Option<Marks>)>>,
    /// The selection that the colour menu is open for, until the text changes.
    colours: Cell<Option<Selection>>,
}

impl FormatBar {
    /// Forgets the active marks, because the text changed.
    pub(super) fn forget(&self) {
        self.marks.set(None);
        self.colours.set(None);
    }
}

impl EditorView {
    /// Adds the listeners that see the end of a selection with the mouse to the editor element.
    /// A mouse up can be over the editor or outside of it.
    pub(super) fn follow_text_drag(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let end = |this: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            this.release_link(cx);
            if this.format_bar.selecting {
                this.format_bar.selecting = false;
                cx.notify();
            }
        };
        element
            .capture_any_mouse_up(cx.listener(end))
            .on_mouse_up_out(MouseButton::Left, cx.listener(end))
    }

    /// Closes the colour menu, as Esc does. False when it was not open.
    pub(super) fn close_colour_menu(&self, cx: &mut Context<Self>) -> bool {
        let open = self.format_bar.colours.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// Tells the toolbar that a mouse down put the caret, thus it hides until the mouse up.
    pub(super) fn start_text_drag(&mut self) {
        self.format_bar.selecting = true;
    }

    /// The marks that all of `selection` has. `None` when no selected text can show styles.
    fn active_marks(&self, selection: Selection, cx: &App) -> Option<Marks> {
        if let Some((shown, marks)) = self.format_bar.marks.get()
            && shown == selection
        {
            return marks;
        }
        let marks = format::active_marks(self.note.read(cx).document(), selection);
        self.format_bar.marks.set(Some((selection, marks)));
        marks
    }

    /// The toolbar above or below the selection, or `None` when it is hidden. It must run
    /// before the view forgets the layouts of the last frame.
    pub(super) fn format_toolbar(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let selection = self.selection.filter(|selection| {
            !selection.is_empty()
                && !self.format_bar.selecting
                && self.block_menu.is_none()
                && !self.links.editing()
                && self.focus.is_focused(window)
        })?;
        let active = self.active_marks(selection, cx)?;
        let mut trigger = self.selection_bounds(selection)?;
        self.clear_column_handles(selection, &mut trigger, window, cx);
        let colours_open = self.format_bar.colours.get() == Some(selection);
        let side = PopupSide::above_within(
            trigger,
            Align::Left,
            match colours_open {
                true => FORMAT_TOOLBAR_COLOURS_HEIGHT,
                false => FORMAT_TOOLBAR_HEIGHT,
            },
            self.list.viewport_bounds(),
            window,
        );
        let theme = Theme::global(cx);
        let view = cx.weak_entity();
        let on_toggle: OnPick<Mark> = Rc::new(move |mark, window, cx| {
            let _ = view.update(cx, |view, cx| view.toggle_mark(mark, window, cx));
        });
        let view = cx.weak_entity();
        let on_link: OnClick = Rc::new(move |window, cx| {
            let _ = view.update(cx, |view, cx| view.open_link_field(window, cx));
        });
        let view = cx.weak_entity();
        let on_colours: OnClick = Rc::new(move |_, cx| {
            let _ = view.update(cx, |view, cx| {
                let open = view.format_bar.colours.get() == Some(selection);
                view.format_bar.colours.set((!open).then_some(selection));
                cx.notify();
            });
        });
        let toolbar = FormatToolbar {
            active,
            on_toggle,
            mark_action: commands::toggle_mark,
            link_action: Box::new(commands::EditLink),
            on_link,
            colours_open,
            on_colours,
        };
        let view = cx.weak_entity();
        let menu = colours_open.then(|| ColourMenu {
            on_pick: Rc::new(move |paint, window, cx| {
                let _ = view.update(cx, |view, cx| view.paint(paint, window, cx));
            }),
            fills_only: false,
            no_fill: true,
        });
        // The menu goes on the far side of the toolbar from the text, thus it does not cover it.
        // Each part keeps its own width: a stretched toolbar shows an empty area.
        let column = div()
            .flex()
            .items_start()
            .map(|this| match side.anchor == Anchor::TopLeft {
                true => this.flex_col(),
                false => this.flex_col_reverse(),
            })
            .gap(theme.to_px(SPACE_XS))
            .child(toolbar)
            .children(menu);
        Some(over_text(column, trigger, side, SPACE, cx))
    }

    /// Moves the top of `trigger`, the box of `selection`, above the column handles of its
    /// table when a toolbar above it would cover them. The handles sit on the top line of the
    /// first row, thus a toolbar over the first rows lets a drag of a column start.
    fn clear_column_handles(
        &self,
        selection: Selection,
        trigger: &mut Bounds<Pixels>,
        window: &Window,
        cx: &App,
    ) {
        let document = self.note.read(cx).document();
        let Some(table) = table::table_of(document, selection.ordered().0.block) else {
            return;
        };
        // The first cell of the table: after the table block and the first row.
        let Some(first) = self.layouts.borrow().get(&(table + 2)).cloned() else {
            return;
        };
        let rem = window.rem_size();
        let line = caret_top(&first, 0, false).y - (CELL_PADDING + BORDER).to_pixels(rem);
        let half = (BLOCK_HANDLE_WIDTH / 2.).to_pixels(rem);
        let toolbar = (SPACE + FORMAT_TOOLBAR_HEIGHT).to_pixels(rem);
        if trigger.top() > line && trigger.top() - toolbar < line + half {
            let lift = trigger.top() - (line - half);
            trigger.origin.y -= lift;
            trigger.size.height += lift;
        }
    }

    /// The box from the top line of `selection` to its bottom line, with its left edge at the
    /// start of the selection, in the layouts of the last frame. A part that is not on the
    /// screen goes to the edge of the list. `None` when no part is on the screen.
    pub(super) fn selection_bounds(&self, selection: Selection) -> Option<Bounds<Pixels>> {
        let layouts = self.layouts.borrow();
        let view = self.list.viewport_bounds();
        let (start, end) = selection.ordered();
        let (first, last) = (layouts.get(&start.block), layouts.get(&end.block));
        let top = match (first, last) {
            (Some(layout), _) => caret_top(layout, start.offset, false),
            (None, Some(layout)) => point(caret_top(layout, 0, false).x, view.top()),
            (None, None) => return None,
        };
        let bottom = last.map_or(view.bottom(), |layout| {
            caret_top(layout, end.offset, false).y + layout.line_height()
        });
        Some(Bounds::from_corners(top, point(top.x, bottom)))
    }
}

/// `popup` `gap` above or below `trigger`, on `side`, over the other elements of the window,
/// and 8 px in from the edges of the window.
pub(super) fn over_text(
    popup: impl IntoElement,
    trigger: Bounds<Pixels>,
    side: PopupSide,
    gap: Rems,
    cx: &App,
) -> AnyElement {
    let theme = Theme::global(cx);
    let gap = theme.to_px(gap);
    let at = match side.anchor == Anchor::TopLeft {
        true => point(trigger.left(), trigger.bottom() + gap),
        false => point(trigger.left(), trigger.top() - gap),
    };
    deferred(
        anchored()
            .anchor(side.anchor)
            .position(at)
            .snap_to_window_with_margin(theme.to_px(SPACE))
            .child(popup),
    )
    .with_priority(POPUP_PRIORITY)
    .into_any_element()
}
