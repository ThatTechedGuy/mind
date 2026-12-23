//! What: This file is responsible for the slash menu. The menu shows the kinds of block that the
//! user can pick after typing "/", and "Database", or in a cell of a table, the actions of the table
//! menu. The active item has the hover fill.
//! Why: as in Notion, the user turns a block into each kind with the keyboard, and sees the
//! names of the kinds. A kind would break a table, thus in a cell "/" gives the table actions
//! (step 5.3 of Slice 5). The editor keeps the state of the menu, thus this part only draws.
//! How: one `RenderOnce` type. It gets the items that match, the index of the active item, the
//! height that the menu can have, and the scroll position. A click on an item gives it to
//! `on_pick`. Each item has the id `("slash-item", index)`, and its label is its name.

use gpui_kit::{
    App, Div, ElementId, MouseButton, Pixels, ScrollHandle, Stateful, TestSupportExt as _, Window,
    div, prelude::*,
};
use mind_editor::{BlockKind, table::TableAction};

use crate::{
    components::{OnPick, controls::floating_panel},
    theme::{
        BORDER, CONTROL_HEIGHT, LINE_UI, Palette, RADIUS_SMALL, SLASH_ICON, SLASH_MENU_WIDTH,
        SPACE, SPACE_XS, TEXT_SMALL, TEXT_UI, Theme, WEIGHT_MEDIUM, WEIGHT_REGULAR,
    },
};

/// One item of the slash menu.
#[derive(Clone, Copy, PartialEq)]
pub enum SlashItem {
    /// Turn the block into this kind.
    Kind(BlockKind),
    /// Make a database inside the page.
    Database,
    /// Do this action of the table menu on the cell.
    Table(TableAction),
}

impl SlashItem {
    /// The name of the item.
    pub fn name(self) -> &'static str {
        match self {
            Self::Kind(kind) => kind.name(),
            Self::Database => "Database",
            Self::Table(action) => action.name(),
        }
    }
}

/// The slash menu.
#[derive(IntoElement)]
pub struct SlashMenu {
    /// The items that match the typed text, in the order of `BlockKind::ALL` or of the table
    /// menu.
    pub items: Vec<SlashItem>,
    /// The index of the active item in `items`: Enter picks it.
    pub active: usize,
    /// The most height of the menu, with its frame. A longer menu scrolls.
    pub max_height: Pixels,
    /// The scroll position of the items. The editor scrolls the active item into view.
    pub scroll: ScrollHandle,
    /// Gives the item that the user clicked.
    pub on_pick: OnPick<SlashItem>,
}

impl RenderOnce for SlashMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let palette = theme.palette();
        let items = self.items.into_iter().enumerate().map(|(index, item)| {
            let on_pick = self.on_pick.clone();
            menu_item(("slash-item", index as u64), index == self.active, palette)
                .on_click(move |_, window, cx| on_pick(item, window, cx))
                .child(sign(item, palette))
                .child(item.name())
                .test_support()
                .aria_label(item.name())
        });
        menu_panel("slash-menu", self.max_height, &self.scroll, theme)
            .children(items)
            .test_support()
    }
}

/// The frame of a menu that opens in the text, such as the slash menu. It is at most `max_height`
/// high, and then its items scroll with `scroll`.
pub(super) fn menu_panel(
    id: &'static str,
    max_height: Pixels,
    scroll: &ScrollHandle,
    theme: &Theme,
) -> Stateful<Div> {
    let palette = theme.palette();
    floating_panel(id, palette)
        .w(SLASH_MENU_WIDTH)
        .max_h(max_height)
        .p(SPACE_XS)
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .font_family(theme.fonts().ui)
        .text_size(TEXT_UI)
        .line_height(LINE_UI)
        .font_weight(WEIGHT_REGULAR)
        .text_color(palette.content_primary)
        // The block under the menu must not also get the click.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// One item of such a menu, with the hover fill while it is `active`.
pub(super) fn menu_item(
    id: impl Into<ElementId>,
    active: bool,
    palette: &Palette,
) -> Stateful<Div> {
    let hover = palette.bg_hover;
    div()
        .id(id)
        .flex_none()
        .h(CONTROL_HEIGHT)
        .px(SPACE)
        .flex()
        .items_center()
        .gap(SPACE)
        .rounded(RADIUS_SMALL)
        .cursor_pointer()
        .when(active, |this| this.bg(hover))
        .hover(move |this| this.bg(hover))
}

/// The box at the left of an item with its sign, such as "H1" or "•" for a kind, or "↑" for
/// Insert above.
fn sign(item: SlashItem, palette: &Palette) -> impl IntoElement {
    let kind = match item {
        SlashItem::Kind(kind) => kind,
        SlashItem::Database => return sign_box("⊞", palette),
        SlashItem::Table(action) => return sign_box(action_sign(action), palette),
    };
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
        BlockKind::Table(_) | BlockKind::TableRow | BlockKind::TableCell { .. } => "▦",
    };
    sign_box(sign, palette)
}

/// The sign of a table action.
fn action_sign(action: TableAction) -> &'static str {
    match action {
        TableAction::InsertAbove => "↑",
        TableAction::InsertBelow => "↓",
        TableAction::InsertLeft => "←",
        TableAction::InsertRight => "→",
        TableAction::DuplicateRow | TableAction::DuplicateColumn | TableAction::DuplicateTable => {
            "⧉"
        }
        TableAction::ClearContents => "⌫",
        TableAction::DeleteRow | TableAction::DeleteColumn | TableAction::DeleteTable => "✕",
        TableAction::HeaderRow => "▤",
        TableAction::HeaderColumn => "▥",
        TableAction::SortAscending => "A↓",
        TableAction::SortDescending => "Z↓",
        TableAction::Fill => "◐",
        TableAction::FitToPageWidth => "↔",
    }
}

/// The box of `sign`, at the left of an item.
pub(super) fn sign_box(sign: &'static str, palette: &Palette) -> Div {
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
