//! What: This file is responsible for the slash menu. The menu shows the kinds of block that the
//! user can pick after typing "/". The active item has the hover fill.
//! Why: as in Notion, the user turns a block into each kind with the keyboard, and sees the
//! names of the kinds. The editor keeps the state of the menu, thus this part only draws.
//! How: one `RenderOnce` type. It gets the kinds that match, the index of the active item, the
//! height that the menu can have, and the scroll position. A click on an item gives its kind
//! to `on_pick`. Each item has the id `("slash-item", index)`, and its label is the name of the
//! kind.

use gpui_kit::{
    App, MouseButton, Pixels, ScrollHandle, TestSupportExt as _, Window, div, prelude::*,
};
use mind_editor::BlockKind;

use crate::{
    components::{OnPick, controls::floating_panel},
    theme::{
        BORDER, CONTROL_HEIGHT, LINE_UI, Palette, RADIUS_SMALL, SLASH_ICON, SLASH_MENU_WIDTH,
        SPACE, SPACE_XS, TEXT_SMALL, TEXT_UI, Theme, WEIGHT_MEDIUM, WEIGHT_REGULAR,
    },
};

/// The slash menu.
#[derive(IntoElement)]
pub struct SlashMenu {
    /// The kinds that match the typed text, in the order of `BlockKind::ALL`.
    pub items: Vec<BlockKind>,
    /// The index of the active item in `items`: Enter picks it.
    pub active: usize,
    /// The most height of the menu, with its frame. A longer menu scrolls.
    pub max_height: Pixels,
    /// The scroll position of the items. The editor scrolls the active item into view.
    pub scroll: ScrollHandle,
    /// Gives the kind that the user clicked.
    pub on_pick: OnPick<BlockKind>,
}

impl RenderOnce for SlashMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let items = self.items.into_iter().enumerate().map(|(index, kind)| {
            let on_pick = self.on_pick.clone();
            div()
                .id(("slash-item", index as u64))
                .flex_none()
                .h(CONTROL_HEIGHT)
                .px(SPACE)
                .flex()
                .items_center()
                .gap(SPACE)
                .rounded(RADIUS_SMALL)
                .cursor_pointer()
                .when(index == self.active, |this| this.bg(palette.bg_hover))
                .hover(|this| this.bg(palette.bg_hover))
                .on_click(move |_, window, cx| on_pick(kind, window, cx))
                .child(sign(kind, palette))
                .child(kind.name())
                .test_support()
                .aria_label(kind.name())
        });
        floating_panel("slash-menu", palette)
            .w(SLASH_MENU_WIDTH)
            .max_h(self.max_height)
            .p(SPACE_XS)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .font_family(theme.fonts().ui)
            .text_size(TEXT_UI)
            .line_height(LINE_UI)
            .font_weight(WEIGHT_REGULAR)
            .text_color(palette.content_primary)
            // The block under the menu must not also get the click.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(items)
            .test_support()
    }
}

/// The box at the left of an item with the sign of its kind, such as "H1" or "•".
fn sign(kind: BlockKind, palette: &Palette) -> impl IntoElement {
    let sign = match kind {
        BlockKind::Paragraph => "T",
        BlockKind::Heading1 => "H1",
        BlockKind::Heading2 => "H2",
        BlockKind::Heading3 => "H3",
        BlockKind::Heading4 => "H4",
        BlockKind::BulletItem => "•",
        BlockKind::NumberedItem => "1.",
        BlockKind::Todo { .. } => "☐",
        BlockKind::Toggle { .. } => "▸",
        BlockKind::ToggleHeading1 { .. } => "▸H1",
        BlockKind::ToggleHeading2 { .. } => "▸H2",
        BlockKind::ToggleHeading3 { .. } => "▸H3",
        BlockKind::ToggleHeading4 { .. } => "▸H4",
        BlockKind::Quote => "“",
        BlockKind::Divider => "—",
        BlockKind::Code { .. } => "</>",
        BlockKind::Callout { .. } => "💡",
        BlockKind::Tabs { .. } | BlockKind::Tab => "⧉",
        BlockKind::Image(_) => "🖼",
        BlockKind::Artifact(_) => "◧",
        BlockKind::Table(_) | BlockKind::TableRow | BlockKind::TableCell => "▦",
    };
    div()
        .flex_none()
        .size(SLASH_ICON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(RADIUS_SMALL)
        .border(BORDER)
        .border_color(palette.border_primary)
        .text_size(TEXT_SMALL)
        .font_weight(WEIGHT_MEDIUM)
        .text_color(palette.content_secondary)
        .child(sign)
}
