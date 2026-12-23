//! What: This file is responsible for the slash menu of the editor. A typed "/" opens it below the
//! "/". The text typed after the "/" makes the menu show fewer kinds. A pick gives the block its
//! kind and removes the typed text. In a cell of a table, the menu shows the actions of the
//! table menu, and a pick removes the typed text and does the action.
//! Why: as in Notion, the user turns a block into each kind with the keyboard, and does not
//! have to know the typed shortcuts.
//! How: `SlashMenu` keeps the block and the place of the "/", and the active item. The items come
//! again from the text at each use, thus an edit, an undo, or a move of the caret out of the typed
//! text closes the menu, and the menu closes when no kind matches. While the menu is open, the view
//! catches ↑, ↓, Enter, and Esc before the text gets them. A kind would break a table, thus a cell
//! gets the actions of `TableAction::of` for a cell, and the typed text after the "/" also finds
//! them by name. Fill colour opens the fill menu below the "/". `slash_menu` uses `PopupSide` with
//! the place of the "/" in the layout of the last frame, thus the menu opens below the "/" when it
//! fits, else above it. `mind_editor::shortcut::turn_into` makes the ops of a pick, which are their
//! own undo group, as a typed shortcut is.

use gpui_kit::{Anchor, ScrollHandle};
use mind_editor::table::{TableAction, TablePart};

use super::{format_bar::over_text, *};
use crate::{
    components::{
        OnPick,
        popup_side::{Align, PopupSide},
        slash_menu::{SlashItem, SlashMenu},
    },
    theme::{SLASH_MENU_HEIGHT, SPACE_XS},
};

/// The state of the open slash menu.
pub(super) struct Slash {
    /// The block of the "/".
    block: BlockId,
    /// The byte offset of the "/" in the block.
    start: usize,
    /// The index of the active item in the kinds that match.
    active: usize,
    /// The scroll position of the items.
    scroll: ScrollHandle,
}

impl EditorView {
    /// Tells the menu that the user typed text at byte `start` of block `block`. When the text
    /// is a "/" (`slash`), it opens the menu there. When the menu is open, its first item
    /// becomes active again, because the typed text changed.
    pub(super) fn typed_in_slash(&mut self, slash: bool, block: usize, start: usize, cx: &App) {
        let data = &self.note.read(cx).document().blocks()[block];
        if let Some(slash) = &mut self.slash {
            slash.active = 0;
            slash.scroll.scroll_to_item(0);
        } else if slash {
            self.slash = Some(Slash {
                block: data.id(),
                start,
                active: 0,
                scroll: ScrollHandle::new(),
            });
        }
    }

    /// The items that match the text after the "/", and the byte range of the "/" and that
    /// text: the kinds, or in a cell, the table actions. `None` when the menu is closed, when
    /// the caret is not after the "/" in its block, or when no item matches.
    fn slash_items(&self, cx: &App) -> Option<(Vec<SlashItem>, Range<usize>)> {
        let slash = self.slash.as_ref()?;
        let caret = self.caret()?;
        let block = &self.note.read(cx).document().blocks()[caret.block];
        if block.id() != slash.block {
            return None;
        }
        let typed = slash.start..caret.offset;
        let query = block.text().get(typed.clone())?.strip_prefix('/')?;
        let items: Vec<_> = match block.kind().is_cell() {
            true => TableAction::of(TablePart::Cell(caret.block))
                .iter()
                .filter(|action| action.matches(query))
                .map(|&action| SlashItem::Table(action))
                .collect(),
            false => BlockKind::ALL
                .into_iter()
                .filter(|kind| kind.matches(query))
                .map(SlashItem::Kind)
                .chain(
                    [SlashItem::Database]
                        .into_iter()
                        .filter(|item| item.name().to_lowercase().contains(&query.to_lowercase())),
                )
                .collect(),
        };
        (!items.is_empty()).then_some((items, typed))
    }

    /// Moves the active item `step` items down, or up for a negative step, and around at the
    /// ends. False when the menu is not open, thus the key moves the caret.
    pub(super) fn slash_step(&mut self, step: isize, cx: &mut Context<Self>) -> bool {
        let Some((items, _)) = self.slash_items(cx) else {
            return false;
        };
        let Some(slash) = &mut self.slash else {
            return false;
        };
        let count = items.len() as isize;
        slash.active =
            (slash.active.min(items.len() - 1) as isize + step).rem_euclid(count) as usize;
        slash.scroll.scroll_to_item(slash.active);
        cx.notify();
        true
    }

    /// Picks the active item, as Enter does. False when the menu is not open.
    pub(super) fn slash_enter(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((items, _)) = self.slash_items(cx) else {
            return false;
        };
        let active = self.slash.as_ref().map_or(0, |slash| slash.active);
        self.slash_pick(items[active.min(items.len() - 1)], cx);
        true
    }

    /// Closes the menu and keeps the typed text, as Esc does. False when the menu is not open,
    /// thus Esc goes on to the window.
    pub(super) fn slash_escape(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.slash_items(cx).is_some();
        self.slash = None;
        cx.notify();
        open
    }

    /// Gives the block of the menu the kind of `item`, or does its table action on the cell,
    /// and removes the "/" and the text after it.
    fn slash_pick(&mut self, item: SlashItem, cx: &mut Context<Self>) {
        let (Some((_, typed)), Some(caret)) = (self.slash_items(cx), self.caret()) else {
            return;
        };
        self.slash = None;
        self.note.update(cx, |note, cx| note.end_action(cx));
        let document = self.note.read(cx).document();
        let kind = match item {
            SlashItem::Kind(kind) => kind,
            SlashItem::Database => {
                self.remove_typed(caret.block, typed, cx);
                cx.emit(MakeDatabase);
                return;
            }
            SlashItem::Table(action) => {
                // The typed text goes first, thus a copy of the row does not copy it.
                let start = typed.start;
                self.remove_typed(caret.block, typed, cx);
                let place = self.slash_place(caret.block, start);
                self.run_table_action(TablePart::Cell(caret.block), action, place, cx);
                return;
            }
        };
        let (ops, caret) = shortcut::turn_into(document, caret.block, typed, kind);
        self.apply(ops, cx);
        self.move_to(caret, false, false, cx);
    }

    /// Removes the "/" and the text after it, which are the bytes `typed` of block `block`.
    fn remove_typed(&mut self, block: usize, typed: Range<usize>, cx: &mut Context<Self>) {
        let data = &self.note.read(cx).document().blocks()[block];
        let op = Op::DeleteText {
            block: data.id(),
            at: typed.start,
            text: data.text()[typed.clone()].to_owned(),
            spans: data.spans().slice(typed.clone()),
        };
        self.apply(vec![op], cx);
        self.move_to(Caret::new(block, typed.start), false, false, cx);
    }

    /// The place below the "/" at `offset` of block `block`, where a menu that a pick opens goes.
    /// `None` when the block is not on the screen.
    fn slash_place(&self, block: usize, offset: usize) -> Option<(Point<Pixels>, Anchor)> {
        let layout = self.layouts.borrow().get(&block)?.clone();
        let top = caret_top(&layout, offset, false);
        Some((point(top.x, top.y + layout.line_height()), Anchor::TopLeft))
    }

    /// The menu below or above the "/", or `None` when it is closed. It closes when the text
    /// loses the focus. It must run before the view forgets the layouts of the last frame.
    pub(super) fn slash_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let items = self
            .slash_items(cx)
            .filter(|_| self.focus.is_focused(window));
        let Some((items, typed)) = items else {
            self.slash = None;
            return None;
        };
        let slash = self.slash.as_ref()?;
        // The block is not on the screen, such as after a scroll: the menu waits for it.
        let layout = self.layouts.borrow().get(&self.caret()?.block)?.clone();
        let trigger = Bounds::new(
            caret_top(&layout, typed.start, false),
            size(px(0.), layout.line_height()),
        );
        let side = PopupSide::within(
            trigger,
            Align::Left,
            SLASH_MENU_HEIGHT,
            self.list.viewport_bounds(),
            window,
        );
        let theme = Theme::global(cx);
        let view = cx.weak_entity();
        let on_pick: OnPick<SlashItem> = Rc::new(move |item, _, cx| {
            let _ = view.update(cx, |view, cx| view.slash_pick(item, cx));
        });
        let menu = SlashMenu {
            active: slash.active.min(items.len() - 1),
            items,
            max_height: side.max_height.min(theme.to_px(SLASH_MENU_HEIGHT)),
            scroll: slash.scroll.clone(),
            on_pick,
        };
        Some(over_text(menu, trigger, side, SPACE_XS, cx))
    }
}
