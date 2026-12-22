//! What: This file is responsible for the table menu in the editor. It opens the menu of a row, a
//! column, or a cell, and does the action that the user picks. The `+` bars and "/" in a cell
//! also do their actions here.
//! Why: the row and column handles, a right-click on a cell, and "/" in a cell all give the same
//! actions (step 5.3 of Slice 5). There is no new shortcut. The rules are in
//! `mind_editor::table`, thus the iPhone app gets the same actions.
//! How: `TableAction::of` gives the entries of the menu, and this file gives each its icon. The
//! menu opens at the pointer with `open_menu`, as the menu of the block handle does, and it keeps
//! the id of its block, thus it stays on its part when other blocks come or go.
//! `table::edit` gives the ops of an action, which are one undo group. A row or a column handle
//! also selects its cells. ⇧ with a click on a handle selects all the rows or the columns from the
//! selection to the handle, and a click on a handle in them keeps them (`table::pick`). Fill
//! colour, Clear contents, and the copy and the removal of rows and columns change the selected
//! range of cells when the menu opened on a cell of it, and `TableAction::label` tells how many
//! rows or columns. Fill colour opens the fill menu in the place of this menu. Fit to page width
//! gives the width of the page to the rules (`fit_table`). To add an entry, add it in
//! `mind_editor::table`, then give it an icon in `look`.

use gpui_kit::{Anchor, assets::IconName, component::menu::PopupMenuItem};
use mind_editor::table::{self, TableAction, TablePart};

use super::{fill_menu::FillTarget, *};
use crate::{components::controls::menu_icon, theme::MENU_WIDTH};

impl EditorView {
    /// Opens the table menu of `part` at the pointer. A row or a column handle also selects
    /// all the cells of its row or column, or of all the rows or columns up to it with ⇧.
    pub(super) fn open_table_menu(
        &mut self,
        part: TablePart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let TablePart::Row(_) | TablePart::Column(_) = part
            && let Some(cells) = table::pick(
                self.note.read(cx).document(),
                part,
                self.selection,
                window.modifiers().shift,
            )
        {
            self.select(cells, false, cx);
        }
        let document = self.note.read(cx).document();
        let id = document.blocks()[part.block()].id();
        let entries: Vec<_> = TableAction::of(part)
            .iter()
            .map(|&action| {
                let label = action.label(document, part, self.selection);
                (action, label, action.is_on(document, part.block()))
            })
            .collect();
        let view = cx.weak_entity();
        self.open_menu(
            id,
            move |menu, _, cx| {
                let theme = Theme::global(cx);
                let (palette, width) = (theme.palette(), theme.to_px(MENU_WIDTH));
                entries
                    .into_iter()
                    .fold(menu.min_w(width), |menu, (action, label, on)| {
                        let view = view.clone();
                        let (icon, danger) = look(action);
                        let item = PopupMenuItem::new(label)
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
        let menu = self.block_menu.take();
        window.focus(&self.focus, cx);
        let Some(index) = self.note.read(cx).document().index_of(id) else {
            return;
        };
        self.run_table_action(part.at(index), action, menu.map(|menu| menu.place()), cx);
    }

    /// Does `action` on `part`, as a pick in the table menu or in the slash menu does. Fill colour
    /// changes the selected range of cells when it holds the cell of the part. It opens the fill
    /// menu at `place`, the place of the menu of the pick, and does nothing when it is `None`.
    pub(super) fn run_table_action(
        &mut self,
        part: TablePart,
        action: TableAction,
        place: Option<(Point<Pixels>, Anchor)>,
        cx: &mut Context<Self>,
    ) {
        match action {
            TableAction::Fill => {
                if let Some(place) = place {
                    let document = self.note.read(cx).document();
                    let cells = table::cells_of(document, part, self.selection);
                    self.fill_cells(cells, place, cx);
                }
            }
            TableAction::FitToPageWidth => self.fit_table(part, cx),
            TableAction::InsertAbove
            | TableAction::InsertBelow
            | TableAction::InsertLeft
            | TableAction::InsertRight
            | TableAction::DuplicateRow
            | TableAction::DuplicateColumn
            | TableAction::ClearContents
            | TableAction::DeleteRow
            | TableAction::DeleteColumn
            | TableAction::HeaderRow
            | TableAction::HeaderColumn
            | TableAction::SortAscending
            | TableAction::SortDescending
            | TableAction::DuplicateTable
            | TableAction::DeleteTable => self.table_action(part, action, cx),
        }
    }

    /// Opens the fill menu of `cells` with its corner at `place`, the place of the menu that
    /// opened it.
    pub(super) fn fill_cells(
        &mut self,
        cells: Vec<usize>,
        place: (Point<Pixels>, Anchor),
        cx: &mut Context<Self>,
    ) {
        let blocks = self.note.read(cx).document().blocks();
        let ids = cells.into_iter().map(|cell| blocks[cell].id()).collect();
        self.open_fill_menu(FillTarget::Cells(ids), place, cx);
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

    /// Does `action` on `part`, and on the selected range of cells when it holds the cell of the
    /// part. Moves the caret where `table::edit` puts it.
    pub(super) fn table_action(
        &mut self,
        part: TablePart,
        action: TableAction,
        cx: &mut Context<Self>,
    ) {
        let document = self.note.read(cx).document();
        let Some((ops, caret)) = table::edit(document, part, action, self.selection) else {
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
        TableAction::DuplicateRow | TableAction::DuplicateColumn | TableAction::DuplicateTable => {
            (IconName::Copy, false)
        }
        TableAction::ClearContents => (IconName::Eraser, false),
        TableAction::DeleteRow | TableAction::DeleteColumn | TableAction::DeleteTable => {
            (IconName::Trash, true)
        }
        TableAction::HeaderRow => (IconName::PanelTop, false),
        TableAction::HeaderColumn => (IconName::PanelLeft, false),
        TableAction::SortAscending => (IconName::ArrowDownAZ, false),
        TableAction::SortDescending => (IconName::ArrowDownZA, false),
        TableAction::Fill => (IconName::Palette, false),
        TableAction::FitToPageWidth => (IconName::MoveHorizontal, false),
    }
}
