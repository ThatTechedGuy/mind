//! What: This file is responsible for the tabs blocks of the editor. A click on a name picks a
//! tab, `+` adds a tab, a double-click on a name renames it, and the menu of a name deletes it.
//! Why: the active tab is in the kind of the block (decision 1 of Slice 4), and a tab is a block
//! with its blocks as children. Thus each change is ops of today: the database keeps it, each
//! view of the note shows it, and ⌘Z takes it back.
//! How: methods of `EditorView` that send the ops of `mind_editor::tabs`. `TabRename` keeps the
//! input of a rename. Enter or a click out of it gives the tab the new name, as one undo step,
//! and Esc keeps the old name. `tabs_props` gives the row of a tabs block its names, and
//! `tab_strip` makes the `TabStrip` of the row with the callbacks of the editor. A caret in a
//! tab that a pick hides goes to the first line of the tab that shows.

use gpui_kit::{
    WeakEntity,
    assets::IconName,
    base::input::InputState,
    component::menu::{PopupMenu, PopupMenuItem},
};
use mind_editor::tabs;

use super::*;
use crate::components::{OnClick, OnPick, controls::menu_icon, tab_strip::TabStrip};

/// The rename of one tab: the tabs block, the tab, and the input in the place of its name.
pub(super) struct TabRename {
    /// The tabs block of the tab.
    tabs: BlockId,
    /// The tab that the user renames.
    tab: BlockId,
    /// The input of the name.
    input: Entity<InputState>,
    /// The listener for the input.
    _events: Subscription,
}

/// All that the row of a tabs block shows of its tabs.
#[derive(PartialEq)]
pub(super) struct TabsProps {
    /// The names of the tabs, from left to right.
    pub names: Vec<SharedString>,
    /// The index of the tab that shows.
    pub active: usize,
    /// The index of the tab that the user renames, and the input of its name.
    pub rename: Option<(usize, Entity<InputState>)>,
}

/// The `TabStrip` of tabs block `block`, which calls `editor` back.
pub(super) fn tab_strip(
    editor: &WeakEntity<EditorView>,
    block: usize,
    props: &TabsProps,
) -> TabStrip {
    type Call = fn(&mut EditorView, usize, usize, &mut Window, &mut Context<EditorView>);
    let on_tab = |call: Call| -> OnPick<usize> {
        let editor = editor.clone();
        Rc::new(move |number, window, cx| {
            let _ = editor.update(cx, |editor, cx| call(editor, block, number, window, cx));
        })
    };
    let on_click = |call: fn(&mut EditorView, usize, &mut Window, &mut Context<EditorView>)| {
        let editor = editor.clone();
        let on: OnClick = Rc::new(move |window, cx| {
            let _ = editor.update(cx, |editor, cx| call(editor, block, window, cx));
        });
        on
    };
    TabStrip {
        block,
        names: props.names.clone(),
        active: props.active,
        rename: props.rename.clone(),
        on_pick: on_tab(EditorView::pick_tab),
        on_rename: on_tab(EditorView::start_tab_rename),
        on_menu: on_tab(EditorView::open_tab_menu),
        on_escape: on_click(|editor, _, window, cx| editor.end_tab_rename(false, window, cx)),
        on_add: on_click(EditorView::add_tab),
    }
}

impl EditorView {
    /// The names and the active tab of tabs block `block`, or `None` for another kind.
    pub(super) fn tabs_props(&self, block: usize, cx: &App) -> Option<TabsProps> {
        let document = self.note.read(cx).document();
        let data = &document.blocks()[block];
        data.kind().active_tab()?;
        let tabs = document.tabs(block);
        let rename = self
            .tab_rename
            .as_ref()
            .filter(|rename| rename.tabs == data.id())
            .and_then(|rename| {
                let tab = document.index_of(rename.tab)?;
                Some((tabs.iter().position(|&at| at == tab)?, rename.input.clone()))
            });
        let names = tabs
            .iter()
            .map(|&tab| SharedString::from(document.blocks()[tab].text().to_owned()))
            .collect();
        Some(TabsProps {
            names,
            active: tabs::active(document, block),
            rename,
        })
    }

    /// Makes tab `number` of tabs block `block` active, as a click on its name does.
    fn pick_tab(&mut self, block: usize, number: usize, _: &mut Window, cx: &mut Context<Self>) {
        let document = self.note.read(cx).document();
        let Some(op) = tabs::pick(document, block, number) else {
            return;
        };
        let children = block + 1..document.children_end(block);
        self.apply(vec![op], cx);
        cx.notify();
        let document = self.note.read(cx).document();
        let hides_caret = self.selection.is_some_and(|s| {
            children.contains(&s.head.block) || children.contains(&s.anchor.block)
        });
        if hides_caret {
            let caret = document
                .text_block_after(block)
                .map_or(Caret::new(document.shown_block(block), 0), |at| {
                    Caret::new(at, 0)
                });
            self.move_to(caret, false, false, cx);
        }
    }

    /// Adds a tab to tabs block `block`, makes it active, and puts the caret in it.
    fn add_tab(&mut self, block: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (ops, caret) = tabs::add(self.note.read(cx).document(), block);
        self.apply(ops, cx);
        window.focus(&self.focus, cx);
        self.move_to(caret, false, false, cx);
    }

    /// Puts an input with the name of tab `number` of tabs block `block` in the place of the
    /// name, and focuses it with all the name selected.
    fn start_tab_rename(
        &mut self,
        block: usize,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let document = self.note.read(cx).document();
        let Some(&tab) = document.tabs(block).get(number) else {
            return;
        };
        let (tabs, tab, name) = (
            document.blocks()[block].id(),
            document.blocks()[tab].id(),
            document.blocks()[tab].text().to_owned(),
        );
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let events = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.end_tab_rename(true, window, cx),
            // A click in another place keeps the name, and the focus goes there.
            InputEvent::Blur => this.finish_tab_rename(true, cx),
            _ => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.tab_rename = Some(TabRename {
            tabs,
            tab,
            input,
            _events: events,
        });
        cx.notify();
    }

    /// Ends the rename of a tab and gives the focus back to the text. With `keep`, the tab
    /// gets the typed name. Else it keeps its old name, as Esc does.
    fn end_tab_rename(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_tab_rename(keep, cx);
        window.focus(&self.focus, cx);
    }

    /// Ends the rename of a tab. With `keep`, the tab gets the typed name, as one undo step.
    fn finish_tab_rename(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(rename) = self.tab_rename.take() else {
            return;
        };
        cx.notify();
        let name = rename.input.read(cx).value().to_string();
        let document = self.note.read(cx).document();
        if let (true, Some(tab)) = (keep, document.index_of(rename.tab)) {
            let ops = tabs::rename(document, tab, &name);
            self.apply(ops, cx);
        }
    }

    /// Opens the menu of tab `number` of tabs block `block` at the pointer. It has Delete.
    fn open_tab_menu(
        &mut self,
        block: usize,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.note.read(cx).document().blocks()[block].id();
        let view = cx.weak_entity();
        self.open_menu(
            id,
            move |menu: PopupMenu, _, cx| {
                let palette = Theme::global(cx).palette();
                menu.min_w(Theme::global(cx).to_px(crate::theme::MENU_WIDTH))
                    .item(
                        PopupMenuItem::new("Delete")
                            .icon(menu_icon(IconName::Trash, palette))
                            .danger()
                            .on_click(move |_, window, cx| {
                                let _ = view.update(cx, |view, cx| {
                                    view.delete_tab(id, number, window, cx);
                                });
                            }),
                    )
            },
            window,
            cx,
        );
    }

    /// Removes tab `number` of tabs block `id` with its blocks. ⌘Z gives them back.
    fn delete_tab(
        &mut self,
        id: BlockId,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.block_menu = None;
        window.focus(&self.focus, cx);
        let document = self.note.read(cx).document();
        let Some(block) = document.index_of(id) else {
            return;
        };
        let ops = tabs::remove(document, block, number);
        // The caret goes before the removed blocks: the tab, or the tabs block when it was the
        // only tab. A change of the active index can come after the removal.
        let removal = ops
            .iter()
            .find(|op| matches!(op, Op::RemoveBlocks { .. }))
            .cloned();
        let Some(removal) = removal else {
            return;
        };
        let at = document.index_of(removal.block()).unwrap_or(block);
        self.apply(ops, cx);
        let caret = Caret::end_of(&removal, at, self.note.read(cx).document());
        self.move_to(caret, false, false, cx);
    }
}
