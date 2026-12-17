//! What: This file is responsible for the place where a menu or popover opens next to the button or
//! row that opens it. It also gives how tall the menu can be there.
//! Why: a menu must never cover the place that opens it. GPUI Kit puts a menu below its
//! trigger, and when the menu is too tall for the window, it moves the menu up over the trigger.
//! How: `PopupSide::of` takes the bounds of the trigger, and `within` also takes the area that
//! the popup must stay in. The popup opens below when the space there is enough, else on the
//! side with more space. `above_within` tries above first. A menu is never taller than the space on its side, thus a long menu
//! scrolls and the window does not move it. `Beside` measures its trigger at each frame, thus
//! the side is ready when the popup opens.

use crate::theme::MENU_HEIGHT;
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, Context, ElementId, Pixels, Rems, StyleRefinement, Window,
    base::StyledExt as _,
    canvas,
    component::{
        button::Button,
        menu::{DropdownMenu as _, PopupMenu},
    },
    div, point,
    prelude::*,
    px, size,
};

use crate::theme::ROW_HEIGHT;

/// The space between a popup and its trigger and the space between a popup and the edge of the
/// window, together. GPUI Kit puts a popup 4 pixels from its trigger and 8 pixels in from the
/// edge of the window.
const EDGE: Pixels = px(12.);

/// The border and the padding of a menu around its items. `max_h` limits only the items.
const MENU_FRAME: Pixels = px(10.);

/// The side of its trigger where a popup opens, and the most height that it can have there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupSide {
    /// The corner of the popup at the trigger: a top corner opens below the trigger, a bottom
    /// corner opens above it.
    pub anchor: Anchor,
    /// The most height of the popup on its side.
    pub max_height: Pixels,
}

/// The edge of the trigger that the popup lines up with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// The left edges, for a trigger on the left of its row.
    Left,
    /// The right edges, for a trigger on the right of its row.
    Right,
}

impl PopupSide {
    /// The side for a popup of the usual height `needed` that opens from `trigger`.
    pub fn of(trigger: Bounds<Pixels>, align: Align, needed: Rems, window: &Window) -> Self {
        let area = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        Self::within(trigger, align, needed, area, window)
    }

    /// The side for a popup that must stay in `area`, such as a menu of the editor, which must
    /// not cover the tab bar.
    pub fn within(
        trigger: Bounds<Pixels>,
        align: Align,
        needed: Rems,
        area: Bounds<Pixels>,
        window: &Window,
    ) -> Self {
        Self::place(trigger, align, needed, area, false, window)
    }

    /// The side for a popup that opens above its trigger when the space there is enough, else
    /// on the side with more space, such as the format toolbar over the selected text.
    pub fn above_within(
        trigger: Bounds<Pixels>,
        align: Align,
        needed: Rems,
        area: Bounds<Pixels>,
        window: &Window,
    ) -> Self {
        Self::place(trigger, align, needed, area, true, window)
    }

    /// The side in `area`. With `above_first`, the popup opens above when it fits there, else
    /// below when it fits there.
    fn place(
        trigger: Bounds<Pixels>,
        align: Align,
        needed: Rems,
        area: Bounds<Pixels>,
        above_first: bool,
        window: &Window,
    ) -> Self {
        let needed = needed.to_pixels(window.rem_size());
        let below = area.bottom() - trigger.bottom() - EDGE;
        let above = trigger.top() - area.top() - EDGE;
        let up = match above_first {
            true => above >= needed || above > below,
            false => below < needed && above > below,
        };
        let anchor = match (up, align) {
            (false, Align::Left) => Anchor::TopLeft,
            (false, Align::Right) => Anchor::TopRight,
            (true, Align::Left) => Anchor::BottomLeft,
            (true, Align::Right) => Anchor::BottomRight,
        };
        let space = if up { above } else { below };
        Self {
            anchor,
            max_height: (space - MENU_FRAME).max(px(0.)),
        }
    }

    /// The side for a menu that a click on a button opens, from the pointer on that button.
    /// The button is at most one row high, thus the box of one row above and below the pointer
    /// holds it, and the menu fits beside that box.
    pub fn at_pointer(align: Align, window: &Window) -> Self {
        let pointer = window.mouse_position();
        let row = ROW_HEIGHT.to_pixels(window.rem_size());
        let trigger = Bounds::new(point(pointer.x, pointer.y - row), size(px(0.), row * 2.));
        Self::of(trigger, align, MENU_HEIGHT, window)
    }

    /// Keeps `menu` in the height of this side. A longer menu scrolls.
    pub fn fit(self, menu: PopupMenu) -> PopupMenu {
        menu.max_h(self.max_height).scrollable(true)
    }
}

/// A trigger, measured at each frame, and the popup that it opens on the side that `build`
/// gets.
#[derive(IntoElement)]
pub struct Beside {
    id: ElementId,
    align: Align,
    needed: Rems,
    style: StyleRefinement,
    build: Box<dyn FnOnce(PopupSide) -> AnyElement>,
}

/// Makes the trigger and its popup with `build`, for a popup of the usual height `needed`. `id`
/// must be unique for the trigger.
pub fn beside<E: IntoElement>(
    id: impl Into<ElementId>,
    align: Align,
    needed: Rems,
    build: impl FnOnce(PopupSide) -> E + 'static,
) -> Beside {
    Beside {
        id: id.into(),
        align,
        needed,
        style: StyleRefinement::default(),
        build: Box::new(move |side| build(side).into_any_element()),
    }
}

/// A button that opens the menu that `items` makes, beside the button and never over it.
pub fn dropdown(
    id: impl Into<ElementId>,
    button: Button,
    align: Align,
    items: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> Beside {
    beside(id, align, MENU_HEIGHT, move |side| {
        button.dropdown_menu_with_anchor(side.anchor, move |menu, window, cx| {
            side.fit(items(menu, window, cx))
        })
    })
}

// The style of the box around the trigger, such as `w_full` for a row.
impl Styled for Beside {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Beside {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let trigger = window.use_keyed_state(self.id, cx, |_, _| None::<Bounds<Pixels>>);
        // Before the first frame, the trigger has no bounds yet: the popup opens below.
        let bounds = trigger.read(cx).unwrap_or_default();
        let side = PopupSide::of(bounds, self.align, self.needed, window);
        div()
            .relative()
            .refine_style(&self.style)
            .child((self.build)(side))
            .child(
                canvas(
                    move |bounds, _, cx| trigger.update(cx, |trigger, _| *trigger = Some(bounds)),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }
}
