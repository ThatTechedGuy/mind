//! What: This file is responsible for the marker at the left of a block. It draws the bullet of a
//! list item, the number of a numbered item, the checkbox of a to-do, the chevron of a toggle,
//! the icon of a callout, and the line of a quote.
//! Why: the editor and, later, the menus that show a block draw the same markers. A marker
//! only draws what it gets, thus it stays out of the editor.
//! How: one function. It gets the kind, the depth, the number, and the line height of the
//! block, and the callback of a click on the checkbox of a to-do or on the chevron of a
//! toggle. It returns the marker, or nothing for a kind with no marker. The marker is as high
//! as the first line, thus it stays at the first line when the text wraps. The line of a quote
//! is as high as the whole block. The chevron points right while the toggle is closed, and
//! down while it is open. A spring turns it, and a row that comes on the screen shows it at
//! its place with no turn.

use std::f32::consts::FRAC_PI_2;

use gpui_kit::{
    AnimationExt as _, AnyElement, MouseButton, Rems, Role, SpringAnimation, TestSupportExt as _,
    Transformation, assets::IconName, div, prelude::*, radians, svg,
};
use mind_editor::BlockKind;

use crate::{
    components::{OnClick, controls::checkbox},
    theme::{
        BLOCK_MARKER_WIDTH, CHEVRON_SIZE, CHEVRON_TURN, ICON_SIZE, Palette, QUOTE_LINE_WIDTH,
        QUOTE_PADDING, RADIUS_HANDLE, TEXT_BULLET, TEXT_CALLOUT_ICON,
    },
};

/// The bullets of the list items, by depth, as in Notion: a disc, a circle, and a square, then
/// the disc again.
const BULLETS: [&str; 3] = ["•", "◦", "▪"];

/// The marker of block `block`, which has `kind` at `depth`, and lines of height `line`.
/// `number` is the number of a numbered item, and `on_click` is called when the user clicks the
/// checkbox of a to-do or the chevron of a toggle or a toggle heading. `None` for a kind with no marker. The marker
/// has the id `("block-marker", block)`, and its label is the bullet, the number, the icon,
/// "quote", or "toggle". The chevron tells the tests whether the toggle is open.
pub fn block_marker(
    block: usize,
    kind: BlockKind,
    depth: u8,
    number: usize,
    line: Rems,
    palette: &Palette,
    on_click: Option<OnClick>,
) -> Option<AnyElement> {
    let id = ("block-marker", block as u64);
    let bullet = kind == BlockKind::BulletItem;
    let icon = kind.colour().is_some();
    let glyph = match kind {
        BlockKind::BulletItem => BULLETS[depth as usize % BULLETS.len()].to_owned(),
        BlockKind::NumberedItem => format!("{number}."),
        // shortcut: each callout has the 💡 (decision 3 of Slice 4). A step that lets the user
        // pick the icon keeps it in the text of the block or in its kind data.
        BlockKind::Callout { .. } => "💡".to_owned(),
        BlockKind::Todo { checked } => {
            let group = format!("todo-{block}").into();
            let box_ = checkbox(id, Some(checked), true, group, palette, on_click);
            // A click on the checkbox does not also put the caret in the text.
            let marker = marker_box(line)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(box_);
            return Some(marker.into_any_element());
        }
        BlockKind::Toggle { open }
        | BlockKind::ToggleHeading1 { open }
        | BlockKind::ToggleHeading2 { open }
        | BlockKind::ToggleHeading3 { open }
        | BlockKind::ToggleHeading4 { open } => {
            return Some(chevron(block, open, line, palette, on_click));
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
        | BlockKind::Code { .. }
        | BlockKind::Tabs { .. }
        | BlockKind::Tab
        | BlockKind::Image(_)
        | BlockKind::Artifact(_)
        | BlockKind::Table(_)
        | BlockKind::TableRow
        | BlockKind::TableCell { .. } => return None,
    };
    Some(
        marker_box(line)
            .id(id)
            .when(bullet, |this| this.text_size(TEXT_BULLET))
            .when(icon, |this| this.text_size(TEXT_CALLOUT_ICON))
            .child(glyph.clone())
            .test_support()
            .aria_label(glyph)
            .into_any_element(),
    )
}

/// The chevron of toggle `block`, which points down while the toggle is `open`. A click on it
/// calls `on_click`, and does not also put the caret in the text.
fn chevron(
    block: usize,
    open: bool,
    line: Rems,
    palette: &Palette,
    on_click: Option<OnClick>,
) -> AnyElement {
    // A quarter turn from right to down, as a value from 0 to 1.
    let turn = SpringAnimation::new(CHEVRON_TURN).to(if open { 1. } else { 0. });
    let icon = svg()
        .path(IconName::ChevronRight.path())
        .size(CHEVRON_SIZE)
        .text_color(palette.content_secondary)
        .with_spring(("toggle-turn", block as u64), turn, |icon, turn| {
            icon.with_transformation(Transformation::rotate(radians(turn * FRAC_PI_2)))
        });
    marker_box(line)
        .id(("block-marker", block as u64))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .size(ICON_SIZE)
                .flex()
                .items_center()
                .justify_center()
                .rounded(RADIUS_HANDLE)
                .hover(|style| style.bg(palette.bg_hover))
                .child(icon),
        )
        .when_some(on_click, |this, on_click| {
            this.cursor_pointer().on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_click(window, cx);
            })
        })
        .test_support()
        .role(Role::Button)
        .aria_label("toggle")
        .aria_expanded(open)
        .into_any_element()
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
