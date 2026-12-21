//! What: This file is responsible for the table menu in the editor. It opens the menu of a row, a
//! column, or a cell, and does the action that the user picks. The `+` bars and "/" in a cell
//! also do their actions here.
//! Why: the row and column handles, a right-click on a cell, and "/" in a cell all give the same
//! actions (step 5.3 of Slice 5). There is no new shortcut. The rules are in
//! `mind_editor::table`, thus the iPhone app gets the same actions.
//! How: `TableAction::of` gives the entries of the menu, and this file gives each its icon. The
//! menu opens at the pointer with `open_menu`, as the menu of the block handle does, and it keeps
//! the id of its block, thus it stays on its part when other blocks come or go.
//! `table::edit` gives the ops of an action, which are one undo group. To add an entry, add it
//! in `mind_editor::table`, then give it an icon in `look`.

use gpui_kit::{assets::IconName, component::menu::PopupMenuItem};
use mind_editor::table::{self, TableAction, TablePart};

use super::*;
use crate::{components::controls::menu_icon, theme::MENU_WIDTH};

impl EditorView {
    /// Opens the table menu of `part` at the pointer.
    pub(super) fn open_table_menu(
        &mut self,
        part: TablePart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let document = self.note.read(cx).document();
        let id = document.blocks()[part.block()].id();
        let entries: Vec<_> = TableAction::of(part)
            .iter()
            .map(|&action| (action, action.is_on(document, part.block())))
            .collect();
        let view = cx.weak_entity();
        self.open_menu(
            id,
            move |menu, _, cx| {
                let theme = Theme::global(cx);
                let (palette, width) = (theme.palette(), theme.to_px(MENU_WIDTH));
                entries
                    .into_iter()
                    .fold(menu.min_w(width), |menu, (action, on)| {
                        let view = view.clone();
                        let (icon, danger) = look(action);
                        let item = PopupMenuItem::new(action.name())
                            .icon(menu_icon(icon, palette))
                            .checked(on)
                            .on_click(move |_, window, cx| {
                                let _ = view.update(cx, |view, cx| {
                                    view.run_table_menu(id, part, action, window, cx);
                                });
                            });
                        menu.item(if danger { item.danger() } else { item })
                    })
            },
            window,
            cx,
        );
    }

    /// Does `action` on `part`, whose block has the id `id`, and gives the focus back to the
    /// text.
    fn run_table_menu(
        &mut self,
        id: BlockId,
        part: TablePart,
        action: TableAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.block_menu = None;
        window.focus(&self.focus, cx);
        if let Some(index) = self.note.read(cx).document().index_of(id) {
            self.table_action(part.at(index), action, cx);
        }
    }

    /// A click on a `+` bar: does `action` on `part`, and gives the focus to the text.
    pub(super) fn add_from_bar(
        &mut self,
        part: TablePart,
        action: TableAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.table_action(part, action, cx);
    }

    /// Does `action` on `part`, and moves the caret where `table::edit` puts it.
    pub(super) fn table_action(
        &mut self,
        part: TablePart,
        action: TableAction,
        cx: &mut Context<Self>,
    ) {
        let document = self.note.read(cx).document();
        let Some((ops, caret)) = table::edit(document, part, action) else {
            return;
        };
        self.apply(ops, cx);
        match caret {
            Some(caret) => self.move_to(caret, false, false, cx),
            None => cx.notify(),
        }
    }
}

/// The icon of `action` in the menu, and true when it removes data, thus it is red.
fn look(action: TableAction) -> (IconName, bool) {
    match action {
        TableAction::InsertAbove => (IconName::ArrowUp, false),
        TableAction::InsertBelow => (IconName::ArrowDown, false),
        TableAction::InsertLeft => (IconName::ArrowLeft, false),
        TableAction::InsertRight => (IconName::ArrowRight, false),
        TableAction::DuplicateRow | TableAction::DuplicateColumn => (IconName::Copy, false),
        TableAction::ClearContents => (IconName::Eraser, false),
        TableAction::DeleteRow | TableAction::DeleteColumn => (IconName::Trash, true),
        TableAction::HeaderRow => (IconName::PanelTop, false),
        TableAction::HeaderColumn => (IconName::PanelLeft, false),
        TableAction::SortAscending => (IconName::ArrowDownAZ, false),
        TableAction::SortDescending => (IconName::ArrowDownZA, false),
    }
}
