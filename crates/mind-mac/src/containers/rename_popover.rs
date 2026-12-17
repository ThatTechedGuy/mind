//! What: the rename popover of a note: in one line, a button with the icon of the note and a
//! text input with its title. The icon button opens the icon picker, which sets or removes the
//! icon of the note.
//! Why: as in Notion, "Rename" in the menu of a note changes its title and its icon in one
//! place. The sidebar and the Library open the same popover under the row of the note. The
//! title changes at once in each place that shows it.
//! How: a view that holds the input and the picker. Each change of the title text, and each
//! pick of an icon, goes to the library at once. Enter, Esc, or a click outside closes the
//! popover; Esc also puts back the title from before. The view that shows the row keeps the
//! popover in an `OpenRenamePopover`, and `with_rename_popover` wraps only that row in a GPUI
//! Kit popover, thus the other rows cost no more than before.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Context, DismissEvent, ElementId, Entity, EventEmitter, Focusable as _,
    ScrollHandle, StyleRefinement, Subscription, TestSupportExt as _, Window,
    base::{
        Selectable,
        input::{Escape, InputEvent, InputState},
    },
    canvas,
    component::popover::Popover,
    div,
    prelude::*,
};
use mind_core::PageId;

use crate::{
    components::{
        UNTITLED,
        icon_picker::{IconPicker, PickerTab},
        page_row::page_icon,
        popup_side::{Align, beside},
    },
    services::library::Library,
    theme::{
        BORDER, PICKER_POPOVER_HEIGHT, PICKER_WIDTH, RADIUS_SMALL, ROW_HEIGHT, SPACE, SPACE_XS,
        Theme,
    },
};

/// The content of the rename popover of one note.
pub struct RenamePopover {
    /// The notes, to rename the note and to read its icon.
    library: Entity<Library>,
    /// The note.
    id: PageId,
    /// The title from before the popover opened, which Esc puts back.
    original: String,
    /// The input of the title.
    input: Entity<InputState>,
    /// `true` while the icon picker shows.
    picker: bool,
    /// The open tab of the icon picker. It stays when the picker closes and opens again.
    tab: PickerTab,
    /// The scroll position of the groups of the icon picker.
    groups_scroll: ScrollHandle,
    /// `true` until the input gets the focus. The popover draws its content only from the
    /// frame after it opens, and a focus on an input that is not on the screen is lost.
    needs_focus: Rc<Cell<bool>>,
    /// The listener for the input.
    _events: Subscription,
}

impl RenamePopover {
    /// Makes the popover of the note `id`, with all the title selected.
    fn new(
        library: Entity<Library>,
        id: PageId,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(UNTITLED)
                .default_value(title.clone())
        });
        let events = cx.subscribe(&input, move |this, input, event, cx| match event {
            InputEvent::Change => {
                let title = input.read(cx).value().to_string();
                this.library
                    .update(cx, |library, cx| library.rename(id, &title, cx));
            }
            // Enter ends the rename. The title is already saved.
            InputEvent::PressEnter { .. } => cx.emit(DismissEvent),
            _ => {}
        });
        Self {
            library,
            id,
            original: title,
            input,
            picker: false,
            tab: PickerTab::default(),
            groups_scroll: ScrollHandle::new(),
            needs_focus: Rc::new(Cell::new(true)),
            _events: events,
        }
    }

    /// Closes the popover and puts back the title from before it, in each view and in the
    /// database. An icon that the user picked stays.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.input.read(cx).value() != self.original {
            let (id, original) = (self.id, self.original.clone());
            self.library
                .update(cx, |library, cx| library.rename(id, &original, cx));
        }
        cx.emit(DismissEvent);
    }

    /// Gives the focus back to the title input, thus the user can still type after a click in
    /// the picker.
    fn refocus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }
}

// Lets the view of the row close the popover.
impl EventEmitter<DismissEvent> for RenamePopover {}

impl Render for RenamePopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        // The theme can have changed since the last render.
        self.input
            .update(cx, |input, _| input.set_editor_style(palette.input_style()));
        let page = self.library.read(cx).page(self.id).cloned();
        let title = self.input.read(cx).value().to_string();
        let view = cx.entity().downgrade();
        let line = div()
            .flex()
            .items_center()
            .gap(SPACE)
            .child(
                div()
                    .id("rename-icon")
                    .flex_none()
                    .size(ROW_HEIGHT)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(RADIUS_SMALL)
                    .border(BORDER)
                    .border_color(palette.border_primary)
                    .cursor_pointer()
                    .hover(|style| style.bg(palette.bg_hover))
                    .active(|style| style.bg(palette.bg_pressed))
                    .when(self.picker, |this| this.bg(palette.bg_hover))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.picker = !this.picker;
                        this.refocus(window, cx);
                    }))
                    .children(page.map(|page| page_icon(&page, "rename-icon-image")))
                    .test_support(),
            )
            .child(
                div()
                    .id("rename-title")
                    .flex_1()
                    .min_w_0()
                    .h(ROW_HEIGHT)
                    .px(SPACE)
                    .flex()
                    .items_center()
                    .rounded(RADIUS_SMALL)
                    .border(BORDER)
                    .border_color(palette.border_primary)
                    .bg(palette.bg_base)
                    .child(self.input.clone())
                    .test_support()
                    // The tests read the title in the input from the label.
                    .aria_label(title),
            );
        let picker = self.picker.then(|| {
            let (tab_view, pick_view) = (view.clone(), view);
            div()
                .pt(SPACE_XS)
                .border_t(BORDER)
                .border_color(palette.divider)
                .child(IconPicker {
                    tab: self.tab,
                    scroll: self.groups_scroll.clone(),
                    on_tab: Rc::new(move |tab, window, cx| {
                        let _ = tab_view.update(cx, |this, cx| {
                            this.tab = tab;
                            this.refocus(window, cx);
                        });
                    }),
                    // A pick sets the icon of the note and hides the picker.
                    on_pick: Rc::new(move |icon, window, cx| {
                        let _ = pick_view.update(cx, |this, cx| {
                            let id = this.id;
                            this.library
                                .update(cx, |library, cx| library.set_icon(id, icon, cx));
                            this.picker = false;
                            this.refocus(window, cx);
                        });
                    }),
                })
        });
        div()
            .id("rename-popover-content")
            .w(PICKER_WIDTH)
            .flex()
            .flex_col()
            .gap(SPACE)
            // The input does not use Esc, and sends it up to this element.
            .on_action(cx.listener(|this, _: &Escape, _, cx| this.cancel(cx)))
            .child(line)
            .children(picker)
            .child(focus_once(&self.input, &self.needs_focus))
    }
}

/// The open rename popover of one row of a view. `K` tells which row: a view can show a note
/// in more than one row.
pub struct OpenRenamePopover<K> {
    /// The row of the popover.
    pub key: K,
    /// The content of the popover.
    popover: Entity<RenamePopover>,
    /// The listener that drops the popover when it closes.
    _dismiss: Subscription,
}

impl<K: 'static> OpenRenamePopover<K> {
    /// Opens the popover of the note `id` for the row `key` of a view. `slot` gives the place in
    /// the view that keeps the popover; it is emptied when the popover closes. Returns `None`
    /// when the note is not in the library.
    pub fn new<V: 'static>(
        key: K,
        id: PageId,
        library: &Entity<Library>,
        slot: fn(&mut V) -> &mut Option<Self>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Option<Self> {
        let title = library.read(cx).page(id)?.title().to_owned();
        let library = library.clone();
        let popover = cx.new(|cx| RenamePopover::new(library, id, title, window, cx));
        let dismiss = cx.subscribe(&popover, move |view, _, _: &DismissEvent, cx| {
            *slot(view) = None;
            cx.notify();
        });
        Some(Self {
            key,
            popover,
            _dismiss: dismiss,
        })
    }

    /// The note of the popover.
    pub fn id(&self, cx: &App) -> PageId {
        self.popover.read(cx).id
    }

    /// Returns `row` wrapped in the popover, which shows under it, or over it when the space
    /// under it is too small. `id` must be unique for the row.
    pub fn wrap(&self, row: AnyElement, id: impl Into<ElementId>, cx: &App) -> AnyElement {
        let popover = self.popover.clone();
        let focus = popover.read(cx).input.focus_handle(cx);
        let dismiss = popover.downgrade();
        let id = id.into();
        beside(
            id.clone(),
            Align::Left,
            PICKER_POPOVER_HEIGHT,
            move |side| {
                Popover::new(id)
                    // The input gets the focus when the popover opens, thus the user can type at once.
                    .track_focus(&focus)
                    .anchor(side.anchor)
                    .open(true)
                    // A click outside closes the popover. The title is already saved.
                    .on_open_change(move |open, _, cx| {
                        if !open {
                            let _ = dismiss.update(cx, |_, cx| cx.emit(DismissEvent));
                        }
                    })
                    // The row keeps the full width of the list.
                    .trigger_style(StyleRefinement::default().w_full())
                    .trigger(Trigger(row))
                    .child(popover)
            },
        )
        // The row keeps the full width of the list.
        .w_full()
        .into_any_element()
    }
}

/// The row under the popover. A popover needs a trigger that it can mark as open. The row
/// shows that its popover is open with its own colour, thus the mark does nothing.
#[derive(IntoElement)]
struct Trigger(AnyElement);

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

impl Selectable for Trigger {
    fn selected(self, _: bool) -> Self {
        self
    }

    fn is_selected(&self) -> bool {
        false
    }
}

/// An empty element that gives the focus to `input` after the first frame that draws it, when
/// `needs_focus` is `true`. As in Notion, all the title is then selected, thus typing replaces
/// it.
pub(crate) fn focus_once(
    input: &Entity<InputState>,
    needs_focus: &Rc<Cell<bool>>,
) -> impl IntoElement {
    let input = input.clone();
    let needs_focus = needs_focus.clone();
    canvas(
        move |_, window, cx| {
            if needs_focus.replace(false) {
                // After the frame, the input is on the screen and can keep the focus.
                window.defer(cx, move |window, cx| {
                    input.update(cx, |input, cx| {
                        input.focus(window, cx);
                        input.select_all(window, cx);
                    });
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}
