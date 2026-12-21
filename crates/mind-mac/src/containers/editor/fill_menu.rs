//! What: This file is responsible for the fill menu. An entry of a menu, such as Colour in the menu
//! of the block handle or Fill colour in the table menu, opens it at the place of that menu. A
//! pick gives a callout or cells of a table a new fill.
//! Why: as in Notion, the user picks the fill of a callout or of cells with the mouse. A menu of
//! GPUI Kit cannot show the swatches of the colour menu, thus the fill menu opens in the place of
//! the menu that opened it, as a submenu. The fill is in the kind of the block (decision 1 of
//! Slice 4, decision 10 of Slice 5), thus a pick is one `SetKinds` op: the database keeps it,
//! each view of the note shows it, and ⌘Z takes it back.
//! How: the view keeps the open menu, the ids of the blocks that it fills, and its place.
//! `open_fill_menu` takes the place of the menu that opened it, such as `BlockMenu::place` or the
//! place of the slash menu, thus each menu of the editor can open it. The menu is the `ColourMenu`
//! of the format toolbar with only the fills. A cell can have no fill, thus its menu also has
//! "Default". A pick, Esc, or a click out of the menu closes it.

use std::collections::HashSet;

use gpui_kit::{Anchor, Pixels, Point, anchored, base::POPUP_PRIORITY, deferred};
use mind_editor::{format::Paint, table};

use super::*;
use crate::{
    components::{OnPick, colour_menu::ColourMenu},
    theme::SPACE,
};

/// The blocks that a fill menu fills.
pub(super) enum FillTarget {
    /// A callout.
    Callout(BlockId),
    /// Cells of a table, in the order of the page.
    Cells(Vec<BlockId>),
}

/// The open fill menu.
pub(super) struct FillMenu {
    /// The blocks of the menu.
    target: FillTarget,
    /// The corner of the menu at the place of the menu that opened it.
    at: Point<Pixels>,
    /// The corner of the menu at `at`.
    anchor: Anchor,
}

impl EditorView {
    /// Opens the fill menu of `target` with its corner `anchor` at `at`, the place of the menu
    /// that opened it, such as from `BlockMenu::place`.
    pub(super) fn open_fill_menu(
        &mut self,
        target: FillTarget,
        (at, anchor): (Point<Pixels>, Anchor),
        cx: &mut Context<Self>,
    ) {
        self.fill_menu = Some(FillMenu { target, at, anchor });
        cx.notify();
    }

    /// Closes the fill menu, as Esc does. False when it was not open.
    pub(super) fn close_fill_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.fill_menu.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// Gives the blocks of the open menu the fill of `paint`, and closes the menu.
    fn pick_fill(&mut self, paint: Paint, cx: &mut Context<Self>) {
        let (Some(open), Paint::Highlight(colour)) = (self.fill_menu.take(), paint) else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        match open.target {
            FillTarget::Callout(id) => {
                let Some(block) = document.index_of(id) else {
                    return;
                };
                let kind = document.blocks()[block].kind();
                let new = kind.with_colour(colour);
                if new != kind {
                    self.set_kind(block, new, cx);
                }
            }
            FillTarget::Cells(ids) => {
                // One pass finds all the cells, also in a table of 1,000 rows.
                let ids: HashSet<_> = ids.into_iter().collect();
                let cells: Vec<_> = (0..document.blocks().len())
                    .filter(|&at| ids.contains(&document.blocks()[at].id()))
                    .collect();
                if let Some(op) = table::fill(document, &cells, colour) {
                    self.apply(vec![op], cx);
                }
            }
        }
    }

    /// The open fill menu, over the rest of the window.
    pub(super) fn fill_menu_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.fill_menu.as_ref()?;
        let view = cx.weak_entity();
        let on_pick: OnPick<Paint> = Rc::new(move |paint, _, cx| {
            let _ = view.update(cx, |view, cx| view.pick_fill(paint, cx));
        });
        let view = cx.weak_entity();
        let menu = div()
            .on_mouse_down_out(move |_, _, cx| {
                let _ = view.update(cx, |view, cx| view.close_fill_menu(cx));
            })
            .child(ColourMenu {
                on_pick,
                fills_only: true,
                no_fill: matches!(open.target, FillTarget::Cells(_)),
            });
        Some(
            deferred(
                anchored()
                    .position(open.at)
                    .anchor(open.anchor)
                    .snap_to_window_with_margin(Theme::global(cx).to_px(SPACE))
                    .child(menu),
            )
            .with_priority(POPUP_PRIORITY)
            .into_any_element(),
        )
    }
}
