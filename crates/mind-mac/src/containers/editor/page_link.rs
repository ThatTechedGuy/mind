//! What: This file is responsible for the links to pages in the editor. It has the menu that a typed
//! "[[" opens, the new page that the menu makes, and a click on a link to a page.
//! Why: as in Notion, "[[" and a part of a title link to a page with the keyboard only. A link to a
//! page in the Trash must not look like a link that works.
//! How: `LinkMenu` keeps the place of the "[[" and the pages that the database gave for the last
//! typed text. Each frame reads the typed text again with `mind_editor::page_links`, asks the
//! database when it changed, and closes the menu when it went, as in the slash menu. The old pages
//! stay until the new ones come, and an Enter in that time waits for them, thus it never picks a
//! page of the old text. A pick puts the link in the place of the typed text, as its own undo step.
//! "New page" makes a page inside this page, and the link goes in when the database has made it. A
//! page that is not in the library is in the Trash or was removed.

use gpui_kit::{PromptLevel, ScrollHandle, Task};
use mind_core::{Page, PageId, PageQuery, PageRow};
use mind_editor::{link::page_of, page_links};

use super::{format_bar::over_text, *};
use crate::{
    components::{
        OnPick,
        link_menu::{LinkItem, LinkMenu as Menu},
        popup_side::{Align, PopupSide},
    },
    containers::page_list::LOAD_FAILED,
    services::{
        alert,
        library::{Library, Section},
    },
    theme::{SLASH_MENU_HEIGHT, SPACE_XS},
};

/// The state of the open menu of the pages.
pub(super) struct LinkMenu {
    /// The block of the "[[".
    block: BlockId,
    /// The byte offset of the "[[" in the block.
    start: usize,
    /// The name of the last question to the database. `None` before the first one.
    asked: Option<String>,
    /// The pages that the database gave for a name, the best match first.
    rows: Vec<PageRow>,
    /// The question to the database, until its answer. To drop it cancels it.
    loading: Option<Task<()>>,
    /// Whether the last question failed.
    failed: bool,
    /// Whether the user pressed Enter before the answer.
    enter: bool,
    /// The index of the active item.
    active: usize,
    /// The scroll position of the items.
    scroll: ScrollHandle,
}

/// The place of the typed "[[" and name: the block, the bytes, and the name.
struct Typed {
    block: usize,
    range: Range<usize>,
    name: String,
}

impl EditorView {
    /// Opens the menu when the user typed "[[" before the caret. The menu that is open stays.
    pub(super) fn typed_in_link(&mut self, cx: &App) {
        let Some(caret) = self.caret() else {
            return;
        };
        let data = &self.note.read(cx).document().blocks()[caret.block];
        if self.link_menu.is_none()
            && let Some(start) = page_links::opened_at(data, caret.offset)
        {
            self.link_menu = Some(LinkMenu {
                block: data.id(),
                start,
                asked: None,
                rows: Vec::new(),
                loading: None,
                failed: false,
                enter: false,
                active: 0,
                scroll: ScrollHandle::new(),
            });
        }
    }

    /// The typed "[[" and name of the open menu. `None` when the menu is closed, or when the caret
    /// left the name.
    fn typed_link(&self, cx: &App) -> Option<Typed> {
        let menu = self.link_menu.as_ref()?;
        let caret = self.caret()?;
        let block = &self.note.read(cx).document().blocks()[caret.block];
        if block.id() != menu.block {
            return None;
        }
        let name = page_links::typed_name(block, menu.start, caret.offset)?;
        Some(Typed {
            block: caret.block,
            range: menu.start..caret.offset,
            name: name.to_owned(),
        })
    }

    /// Asks the database for the pages with `name` in their title.
    fn ask_pages(&mut self, name: String, cx: &mut Context<Self>) {
        let query = PageQuery {
            text: name.clone(),
            titles_only: true,
            ..PageQuery::default()
        };
        let found = self.library.read(cx).find(query, None);
        let loading = cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                let Some(menu) = &mut this.link_menu else {
                    return;
                };
                menu.loading = None;
                menu.failed = found.is_err();
                menu.rows = found.map_or_else(|_| Vec::new(), |batch| batch.rows);
                menu.active = 0;
                menu.scroll.scroll_to_item(0);
                if menu.enter {
                    this.pick_active(cx);
                }
                cx.notify();
            });
        });
        if let Some(menu) = &mut self.link_menu {
            menu.asked = Some(name);
            menu.loading = Some(loading);
        }
    }

    /// The items of the menu for `name`: the pages, and "New page" for a name that no page has.
    fn link_items(&self, name: &str) -> Vec<LinkItem> {
        let Some(menu) = &self.link_menu else {
            return Vec::new();
        };
        let name = name.trim();
        let is_name = |row: &PageRow| row.page().title().to_lowercase() == name.to_lowercase();
        let new = !name.is_empty() && !menu.rows.iter().any(is_name);
        let pages = menu.rows.iter().cloned().map(Box::new).map(LinkItem::Page);
        let new = new.then(|| LinkItem::New(name.to_owned()));
        pages.chain(new).collect()
    }

    /// Moves the active item `step` items down, or up for a negative step, and around at the ends.
    /// False when the menu is not open, thus the key moves the caret.
    pub(super) fn link_step(&mut self, step: isize, cx: &mut Context<Self>) -> bool {
        let Some(typed) = self.typed_link(cx) else {
            return false;
        };
        let count = self.link_items(&typed.name).len();
        if let Some(menu) = self.link_menu.as_mut().filter(|_| count > 0) {
            menu.active = (menu.active as isize + step).rem_euclid(count as isize) as usize;
            menu.scroll.scroll_to_item(menu.active);
            cx.notify();
        }
        true
    }

    /// Picks the active item, as Enter does. False when the menu is not open.
    pub(super) fn link_enter(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(typed) = self.typed_link(cx) else {
            return false;
        };
        let Some(menu) = &mut self.link_menu else {
            return false;
        };
        if menu.asked.as_ref() != Some(&typed.name) || menu.loading.is_some() {
            menu.enter = true;
            cx.notify();
        } else {
            self.pick_active(cx);
        }
        true
    }

    /// Closes the menu and keeps the typed text, as Esc does. False when the menu is not open.
    pub(super) fn link_escape(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.typed_link(cx).is_some();
        self.link_menu = None;
        cx.notify();
        open
    }

    /// Picks the active item, when there is one.
    fn pick_active(&mut self, cx: &mut Context<Self>) {
        let (Some(typed), Some(menu)) = (self.typed_link(cx), &mut self.link_menu) else {
            return;
        };
        menu.enter = false;
        let active = menu.active;
        if let Some(item) = self.link_items(&typed.name).into_iter().nth(active) {
            self.pick_link(item, cx);
        }
    }

    /// Puts a link to the page of `item` in the place of the typed text. For "New page", it first
    /// makes the page inside this page.
    fn pick_link(&mut self, item: LinkItem, cx: &mut Context<Self>) {
        let Some(typed) = self.typed_link(cx) else {
            return;
        };
        self.link_menu = None;
        let title = match item {
            LinkItem::Page(row) => {
                self.insert_link(typed.block, typed.range, row.page(), cx);
                return;
            }
            LinkItem::New(title) => title,
        };
        let block = &self.note.read(cx).document().blocks()[typed.block];
        let (id, text) = (block.id(), block.text()[typed.range.clone()].to_owned());
        let library = self.library.read(cx);
        // A page in the Trash can still be open in this frame. The new page must not go there.
        let parent = library.page(self.page).map(Page::id);
        let (view, library) = (cx.weak_entity(), self.library.downgrade());
        let made = move |page: Page, cx: &mut App| {
            let titled = library.update(cx, |library, cx| {
                library.rename(page.id(), &title, cx);
                library.page(page.id()).cloned()
            });
            let _ = view.update(cx, |view, cx| {
                // The user can have typed on, or removed the text. The link takes only the place of
                // the same text.
                let document = view.note.read(cx).document();
                let same = document.index_of(id).filter(|&block| {
                    let now = document.blocks()[block].text().get(typed.range.clone());
                    now == Some(text.as_str())
                });
                if let (Some(block), Ok(Some(page))) = (same, titled) {
                    view.insert_link(block, typed.range, &page, cx);
                }
            });
        };
        self.library.update(cx, |library, cx| {
            library.create(parent, Section::Private, cx, made);
        });
    }

    /// Puts a link to `page` in the place of the bytes `typed` of block `block`. A caret after them
    /// stays after the link.
    fn insert_link(
        &mut self,
        block: usize,
        typed: Range<usize>,
        page: &Page,
        cx: &mut Context<Self>,
    ) {
        // A rename since the answer of the database is in the library.
        let title = self.library.read(cx).page(page.id()).unwrap_or(page);
        let title = title.title().to_owned();
        self.note.update(cx, |note, cx| note.end_action(cx));
        let at_end = self.caret() == Some(Caret::new(block, typed.end));
        let document = self.note.read(cx).document();
        for op in page_links::insert(document, block, typed, page.id().into(), &title) {
            self.apply(vec![op.clone()], cx);
            let document = self.note.read(cx).document();
            self.selection = match at_end {
                true => Some(Selection::caret(Caret::end_of(&op, block, document))),
                false => self.selection.map(|it| it.after(&op, block, document)),
            };
        }
        // The text that the user types after the link is its own undo step also.
        self.note.update(cx, |note, cx| note.end_action(cx));
        self.typed_style = None;
        cx.notify();
    }

    /// Opens the page `id` of a link, or tells the user that it is not in the library.
    pub(super) fn open_linked_page(&mut self, id: PageId, cx: &mut Context<Self>) {
        match self.library.read(cx).page(id).cloned() {
            Some(page) => cx.emit(OpenPage(page)),
            None => alert::tell(
                PromptLevel::Info,
                "This page is not in your notes",
                "It is in the Trash, or it was deleted.",
                cx,
            ),
        }
    }

    /// The bytes of the links in `spans` to pages that are in the Trash or were deleted.
    pub(super) fn gone_links(&self, spans: &Spans, cx: &App) -> Vec<Range<usize>> {
        let library: &Library = self.library.read(cx);
        spans
            .iter()
            .filter(|span| {
                let page = span.style.link.as_deref().and_then(page_of);
                page.is_some_and(|page| library.page(page.into()).is_none())
            })
            .map(|span| span.range.clone())
            .collect()
    }

    /// The menu below or above the "[[", or `None` when it is closed. It closes when the text loses
    /// the focus. It must run before the view forgets the layouts of the last frame.
    pub(super) fn link_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let typed = self
            .typed_link(cx)
            .filter(|_| self.focus.is_focused(window));
        let Some(typed) = typed else {
            self.link_menu = None;
            return None;
        };
        if self.link_menu.as_ref()?.asked.as_ref() != Some(&typed.name) {
            self.ask_pages(typed.name.clone(), cx);
        }
        let items = self.link_items(&typed.name);
        let menu = self.link_menu.as_ref()?;
        let message = match (items.is_empty(), menu.loading.is_some(), menu.failed) {
            (_, false, true) => Some(LOAD_FAILED),
            // The first answer comes in a few milliseconds, and a message would flash.
            (true, true, _) => return None,
            _ => None,
        };
        // The block is not on the screen, such as after a scroll: the menu waits for it.
        let layout = self.layouts.borrow().get(&typed.block)?.clone();
        let trigger = Bounds::new(
            caret_top(&layout, typed.range.start, false),
            size(px(0.), layout.line_height()),
        );
        let side = PopupSide::within(
            trigger,
            Align::Left,
            SLASH_MENU_HEIGHT,
            self.list.viewport_bounds(),
            window,
        );
        let view = cx.weak_entity();
        let on_pick: OnPick<LinkItem> = Rc::new(move |item, _, cx| {
            let _ = view.update(cx, |view, cx| view.pick_link(item, cx));
        });
        let menu = Menu {
            active: menu.active,
            items,
            message,
            max_height: side
                .max_height
                .min(Theme::global(cx).to_px(SLASH_MENU_HEIGHT)),
            scroll: menu.scroll.clone(),
            on_pick,
        };
        Some(over_text(menu, trigger, side, SPACE_XS, cx))
    }
}
