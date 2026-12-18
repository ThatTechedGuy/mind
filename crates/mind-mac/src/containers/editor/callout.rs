//! What: This file is responsible for the colour menu of a callout. Colour in the menu of the block
//! handle opens it, and a pick gives the callout a new fill.
//! Why: as in Notion, the user picks the fill of a callout with the mouse. The colour is in the
//! kind of the block (decision 1 of Slice 4), thus a pick is one `SetKinds` op: the database
//! keeps it, each view of the note shows it, and ⌘Z takes it back.
//! How: the view keeps the open menu, its block id, and its place, which is the place of the
//! block menu that opened it. The menu is the `ColourMenu` of the format toolbar with only the
//! fills. A pick, Esc, or a click out of the menu closes it.

use gpui_kit::{Anchor, Pixels, Point, anchored, base::POPUP_PRIORITY, deferred};
use mind_editor::format::Paint;

use super::*;
use crate::{
    components::{OnPick, colour_menu::ColourMenu},
    theme::SPACE,
};

/// The open colour menu of a callout.
pub(super) struct CalloutColours {
    /// The callout of the menu.
    block: BlockId,
    /// The corner of the menu at the drag handle.
    at: Point<Pixels>,
    /// The corner of the menu at `at`.
    anchor: Anchor,
}

impl EditorView {
    /// Opens the colour menu of callout `block` at `at`, with its corner `anchor` there.
    pub(super) fn open_callout_colours(
        &mut self,
        block: BlockId,
        at: Point<Pixels>,
        anchor: Anchor,
        cx: &mut Context<Self>,
    ) {
        self.callout_colours = Some(CalloutColours { block, at, anchor });
        cx.notify();
    }

    /// Closes the colour menu of a callout, as Esc does. False when it was not open.
    pub(super) fn close_callout_colours(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.callout_colours.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    /// Gives the callout of the open menu the fill of `paint`, and closes the menu.
    fn pick_fill(&mut self, paint: Paint, cx: &mut Context<Self>) {
        let (Some(open), Paint::Highlight(colour)) = (self.callout_colours.take(), paint) else {
            return;
        };
        cx.notify();
        let document = self.note.read(cx).document();
        let Some(block) = document.index_of(open.block) else {
            return;
        };
        let kind = document.blocks()[block].kind();
        let new = kind.with_colour(colour);
        if new != kind {
            self.set_kind(block, new, cx);
        }
    }

    /// The open colour menu of a callout, over the rest of the window.
    pub(super) fn callout_colours_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.callout_colours.as_ref()?;
        let view = cx.weak_entity();
        let on_pick: OnPick<Paint> = Rc::new(move |paint, _, cx| {
            let _ = view.update(cx, |view, cx| view.pick_fill(paint, cx));
        });
        let view = cx.weak_entity();
        let menu = div()
            .on_mouse_down_out(move |_, _, cx| {
                let _ = view.update(cx, |view, cx| view.close_callout_colours(cx));
            })
            .child(ColourMenu {
                on_pick,
                fills_only: true,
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
