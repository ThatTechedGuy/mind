//! What: This file is responsible for the menu of the block handle. The menu has Turn into,
//! Duplicate, and Delete, and Colour on a callout. It also handles the `+` button, which adds a
//! block below and opens the slash menu.
//! Why: as in Notion, the user changes, copies, and deletes a whole block with the mouse, and
//! adds a block between two blocks.
//! How: the view keeps the open menu and the id of its block, thus the menu stays on its block
//! when other blocks come or go. It draws the menu below or above the drag handle. Each command gives ops from `mind_editor`: `turn_into` for a
//! new kind, and `outline::duplicate` and `outline::remove`, which take the children of the
//! block with it. Colour opens the fill menu of the callout at the place of this menu. On a
//! selected block, Turn into and Delete change all the selected blocks. A command is one click, thus it is one undo group. After it, the text has the focus again.

use gpui_kit::{
    Anchor, DismissEvent, Entity, Focusable as _, Window, anchored,
    assets::IconName,
    base::POPUP_PRIORITY,
    component::menu::{PopupMenu, PopupMenuItem},
    deferred,
};
use mind_editor::{Block, outline};

use super::{fill_menu::FillTarget, *};
use crate::{
    components::{
        controls::menu_icon,
        popup_side::{Align, PopupSide},
    },
    theme::{BLOCK_ADD_SIZE, MENU_HEIGHT, MENU_WIDTH, SPACE, SPACE_XS},
};

/// A command of the menu of a block.
#[derive(Debug, Clone, Copy)]
enum BlockCommand {
    /// Give the block this kind.
    TurnInto(BlockKind),
    /// Open the colour menu of the callout.
    Colour,
    /// Put a copy of the block and its children below them.
    Duplicate,
    /// Remove the block and its children.
    Delete,
}

/// The open menu of a block, or of a part of a table.
pub(super) struct BlockMenu {
    /// The block of the menu.
    pub block: BlockId,
    /// The menu. The view keeps it while it is open, thus it keeps its keyboard selection.
    menu: Entity<PopupMenu>,
    /// The side of the drag handle where the menu opens.
    side: PopupSide,
    /// The corner of the menu at the drag handle.
    at: Point<Pixels>,
    /// The listener that drops the menu when it closes.
    _dismiss: Subscription,
}

impl BlockMenu {
    /// The place of the menu: its corner at the button that opened it, and which corner it is.
    /// A submenu, such as the fill menu, opens there.
    pub(super) fn place(&self) -> (Point<Pixels>, Anchor) {
        (self.at, self.side.anchor)
    }
}

impl EditorView {
    /// Opens the menu of block `block` below or above its drag handle, where the pointer is.
    pub(super) fn open_block_menu(
        &mut self,
        block: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let data = &self.note.read(cx).document().blocks()[block];
        let (id, callout) = (data.id(), data.kind().colour().is_some());
        // A table does not turn into another kind.
        let table = data.kind().is_table();
        let view = cx.weak_entity();
        self.open_menu(
            id,
            move |menu, window, cx| {
                let palette = Theme::global(cx).palette();
                let width = Theme::global(cx).to_px(MENU_WIDTH);
                let command = move |command| {
                    let view = view.clone();
                    move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                        let _ = view.update(cx, |view, cx| view.run(id, command, window, cx));
                    }
                };
                let kinds = {
                    let command = command.clone();
                    move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                        BlockKind::ALL.into_iter().fold(menu, |menu, kind| {
                            menu.item(
                                PopupMenuItem::new(kind.name())
                                    .on_click(command(BlockCommand::TurnInto(kind))),
                            )
                        })
                    }
                };
                menu.min_w(width)
                    .when(!table, |menu| {
                        menu.submenu_with_icon(
                            Some(menu_icon(IconName::Replace, palette)),
                            "Turn into",
                            window,
                            cx,
                            kinds,
                        )
                    })
                    .when(callout, |menu| {
                        menu.item(
                            PopupMenuItem::new("Colour")
                                .icon(menu_icon(IconName::Palette, palette))
                                .on_click(command(BlockCommand::Colour)),
                        )
                    })
                    .item(
                        PopupMenuItem::new("Duplicate")
                            .icon(menu_icon(IconName::Copy, palette))
                            .on_click(command(BlockCommand::Duplicate)),
                    )
                    .item(
                        PopupMenuItem::new("Delete")
                            .icon(menu_icon(IconName::Trash, palette))
                            .danger()
                            .on_click(command(BlockCommand::Delete)),
                    )
            },
            window,
            cx,
        );
    }

    /// Opens the menu that `build` makes for block `id`, below or above the pointer, which is
    /// on the button that opens it. The menu of the block handle and the menu of the language
    /// of a code block use it.
    pub(super) fn open_menu(
        &mut self,
        id: BlockId,
        build: impl FnOnce(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The pointer is on the button, thus the box of one button around the pointer holds
        // it, and the menu opens beside that box, not over the button.
        let pointer = window.mouse_position();
        let height = BLOCK_ADD_SIZE.to_pixels(window.rem_size());
        let trigger = Bounds::new(
            point(pointer.x, pointer.y - height / 2.),
            size(px(0.), height),
        );
        let side = PopupSide::within(
            trigger,
            Align::Left,
            MENU_HEIGHT,
            self.list.viewport_bounds(),
            window,
        );
        let gap = Theme::global(cx).to_px(SPACE_XS);
        let at = match side.anchor {
            Anchor::TopLeft => point(trigger.left(), trigger.bottom() + gap),
            _ => point(trigger.left(), trigger.top() - gap),
        };
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            side.fit(build(menu, window, cx))
        });
        let dismiss = cx.subscribe(&menu, |view, _, _: &DismissEvent, cx| {
            view.block_menu = None;
            cx.notify();
        });
        // The focused menu takes the arrow keys and Esc.
        menu.focus_handle(cx).focus(window, cx);
        self.slash = None;
        self.block_menu = Some(BlockMenu {
            block: id,
            menu,
            side,
            at,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    /// The open menu of a block, beside its drag handle, over the rest of the window.
    pub(super) fn block_menu_view(&self, cx: &App) -> Option<AnyElement> {
        let open = self.block_menu.as_ref()?;
        Some(
            deferred(
                anchored()
                    .position(open.at)
                    .anchor(open.side.anchor)
                    .snap_to_window_with_margin(Theme::global(cx).to_px(SPACE))
                    .child(open.menu.clone()),
            )
            .with_priority(POPUP_PRIORITY)
            .into_any_element(),
        )
    }

    /// Does `command` on the block `id`, and gives the focus back to the text.
    fn run(
        &mut self,
        id: BlockId,
        command: BlockCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let menu = self.block_menu.take();
        let document = self.note.read(cx).document();
        let Some(block) = document.index_of(id) else {
            return;
        };
        window.focus(&self.focus, cx);
        if let (BlockCommand::Colour, Some(menu)) = (command, menu) {
            self.open_fill_menu(FillTarget::Callout(id), menu.place(), cx);
            return;
        }
        // On a selected block, Turn into and Delete change all the selected blocks.
        if let Some(selection) = self.block_selection
            && self
                .selected_range(cx)
                .is_some_and(|range| range.contains(&block))
        {
            match command {
                BlockCommand::TurnInto(kind) => {
                    let document = self.note.read(cx).document();
                    self.apply(
                        selection.turn_into(document, kind).into_iter().collect(),
                        cx,
                    );
                    cx.notify();
                    return;
                }
                BlockCommand::Delete => {
                    self.remove_blocks(cx);
                    return;
                }
                BlockCommand::Colour | BlockCommand::Duplicate => {}
            }
        }
        let document = self.note.read(cx).document();
        let (ops, caret) = match command {
            BlockCommand::Colour => return,
            BlockCommand::TurnInto(kind) => shortcut::turn_into(document, block, 0..0, kind),
            // The copy starts after the last child of the block.
            BlockCommand::Duplicate => (
                vec![outline::duplicate(document, block)],
                Caret::new(document.children_end(block), 0),
            ),
            BlockCommand::Delete => (
                outline::remove(document, outline::with_children(document, block)),
                Caret::new(block, 0),
            ),
        };
        // Turn into the kind that the block already has: nothing changes.
        if ops.is_empty() {
            return;
        }
        let last = ops.last().cloned();
        self.apply(ops, cx);
        // The caret goes to the start of the copy, or of the block before a removed block, or
        // past a divider, as an undo puts it.
        let caret = match (command, last) {
            (BlockCommand::Duplicate | BlockCommand::Delete, Some(op)) => {
                Caret::end_of(&op, caret.block, self.note.read(cx).document())
            }
            _ => caret,
        };
        self.move_to(caret, false, false, cx);
    }

    /// Adds an empty paragraph below block `block` and its children, at the depth of the
    /// block, and types \"/\" in it, thus the slash menu opens, as in Notion.
    pub(super) fn add_below(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.block_menu = None;
        let document = self.note.read(cx).document();
        let end = document.children_end(block);
        let op = Op::InsertBlocks {
            after: Some(document.blocks()[end - 1].id()),
            blocks: vec![
                Block::new(BlockId::new(), String::new())
                    .with_kind(BlockKind::Paragraph, document.blocks()[block].depth()),
            ],
        };
        self.edit(op, Caret::new(end, 0), cx);
        window.focus(&self.focus, cx);
        self.replace(None, "/", false, None, cx);
    }
}
