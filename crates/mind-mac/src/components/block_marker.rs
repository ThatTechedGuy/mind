//! What: This file is responsible for the marker at the left of a block. It draws the bullet of a
//! list item, the number of a numbered item, the checkbox of a to-do, and the line of a quote.
//! Why: the editor and, later, the menus that show a block draw the same markers. A marker
//! only draws what it gets, thus it stays out of the editor.
//! How: one function. It gets the kind, the depth, the number, and the line height of the
//! block, and the callback of a click on the checkbox of a to-do. It returns the marker, or
//! nothing for a kind with no marker. The marker is as high as the first line, thus it stays
//! at the first line when the text wraps. The line of a quote is as high as the whole block.

use gpui_kit::{AnyElement, MouseButton, Rems, TestSupportExt as _, div, prelude::*};
use mind_editor::BlockKind;

use crate::{
    components::{OnClick, controls::checkbox},
    theme::{BLOCK_MARKER_WIDTH, Palette, QUOTE_LINE_WIDTH, QUOTE_PADDING, TEXT_BULLET},
};

/// The bullets of the list items, by depth, as in Notion: a disc, a circle, and a square, then
/// the disc again.
const BULLETS: [&str; 3] = ["•", "◦", "▪"];

/// The marker of block `block`, which has `kind` at `depth`, and lines of height `line`.
/// `number` is the number of a numbered item, and `on_check` is called when the user clicks the
/// checkbox of a to-do. `None` for a kind with no marker. The marker has the id
/// `("block-marker", block)`, and its label is the bullet, the number, or "quote".
pub fn block_marker(
    block: usize,
    kind: BlockKind,
    depth: u8,
    number: usize,
    line: Rems,
    palette: &Palette,
    on_check: Option<OnClick>,
) -> Option<AnyElement> {
    let id = ("block-marker", block as u64);
    let bullet = kind == BlockKind::BulletItem;
    let glyph = match kind {
        BlockKind::BulletItem => BULLETS[depth as usize % BULLETS.len()].to_owned(),
        BlockKind::NumberedItem => format!("{number}."),
        BlockKind::Todo { checked } => {
            let group = format!("todo-{block}").into();
            let box_ = checkbox(id, Some(checked), true, group, palette, on_check);
            // A click on the checkbox does not also put the caret in the text.
            let marker = marker_box(line)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(box_);
            return Some(marker.into_any_element());
        }
        BlockKind::Quote => {
            return Some(
                div()
                    .id(id)
                    .flex_none()
                    .self_stretch()
                    .w(QUOTE_LINE_WIDTH)
                    .mr(QUOTE_PADDING)
                    .bg(palette.content_primary)
                    .test_support()
                    .aria_label("quote")
                    .into_any_element(),
            );
        }
        BlockKind::Paragraph
        | BlockKind::Heading1
        | BlockKind::Heading2
        | BlockKind::Heading3
        | BlockKind::Heading4
        | BlockKind::Divider
        | BlockKind::Code { .. } => return None,
    };
    Some(
        marker_box(line)
            .id(id)
            .when(bullet, |this| this.text_size(TEXT_BULLET))
            .child(glyph.clone())
            .test_support()
            .aria_label(glyph)
            .into_any_element(),
    )
}

/// The box of a marker: as wide as a marker, as high as one line, with the marker in its
/// centre.
fn marker_box(line: Rems) -> gpui_kit::Div {
    div()
        .flex_none()
        .w(BLOCK_MARKER_WIDTH)
        .h(line)
        .flex()
        .items_center()
        .justify_center()
}
