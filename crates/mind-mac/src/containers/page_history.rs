//! What: This file is responsible for the history of a page. The panel shows the versions of the page by
//! time, a preview of the selected version, and the Restore button.
//! Why: the user can see an old text before it comes back, also after an assistant changed the page.
//! How: the list has no text, thus it opens at once, and each selection loads one version. The preview is
//! the editor view of a note that only this panel has and that is never saved. A cover over it takes the
//! clicks, and the page still scrolls. When Tab gives it the keys, the list takes them back.
//! ↑ and ↓ select, as in the search window. Restore goes to the library, which keeps the text of now as a
//! version, and closes the panel. The panel can open on one version, such as the version of another device
//! from the list of the changes that met.

use std::{ops::Range, rc::Rc};

use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, ScrollStrategy, Subscription,
    TestSupportExt as _, UniformListScrollHandle, Window,
    base::input::{MoveDown, MoveUp},
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    relative, uniform_list,
};
use mind_core::{Page, PageVersion, VersionId, date_time};
use mind_editor::{Block, Document};

use crate::{
    app::commands::ClosePanel,
    components::{
        controls::modal_panel, panel_row::PanelRow, scroll_fades::scroll_fades,
        wait_message::WaitMessage,
    },
    containers::{
        editor::{EditorView, INPUT_CONTEXT},
        load::{Load, Wait},
        panel::{panel_backdrop, panel_header},
    },
    services::{
        library::{Library, LibraryEvent},
        note::Note,
    },
    theme::{BORDER, HISTORY_LIST_SHARE, HISTORY_LIST_WIDTH, SPACE, Theme},
};

/// The history of one page.
pub struct PageHistory {
    /// The notes of the app.
    library: Entity<Library>,
    /// The page.
    page: Page,
    /// The versions, the newest first. The first one is the page as it is now.
    versions: Vec<PageVersion>,
    /// The load of the versions.
    list: Load,
    /// The index of the selected version.
    selected: usize,
    /// The view of the selected version, when it is loaded.
    preview: Option<Entity<EditorView>>,
    /// The load of the preview.
    text: Load,
    /// The scroll position of the versions.
    scroll: UniformListScrollHandle,
    /// The keyboard focus of the panel, for ↑ and ↓.
    focus: FocusHandle,
    /// The keyboard focus around the preview, and the listener that takes the keys from it.
    preview_focus: FocusHandle,
    _preview_focused: Subscription,
    /// The version to select when the list loads, such as the version of another device.
    first: Option<VersionId>,
    /// The listener that closes the panel when the page goes to the Trash.
    _library: Subscription,
}

impl PageHistory {
    /// Makes the history of `page`, focuses it, and loads the versions. The version `first` is selected, or
    /// the page as it is now for `None`.
    pub fn new(
        page: Page,
        first: Option<VersionId>,
        library: Entity<Library>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let preview_focus = cx.focus_handle();
        let focused = cx.on_focus_in(&preview_focus, window, |this, window, cx| {
            window.focus(&this.focus, cx);
        });
        let events = cx.subscribe_in(&library, window, |this, _, event, window, cx| {
            if let LibraryEvent::Trashed(ids) = event
                && ids.contains(&this.page.id())
            {
                window.dispatch_action(Box::new(ClosePanel), cx);
            }
        });
        let mut this = Self {
            library,
            page,
            versions: Vec::new(),
            list: Load::default(),
            selected: 0,
            preview: None,
            text: Load::default(),
            scroll: UniformListScrollHandle::new(),
            focus,
            preview_focus,
            _preview_focused: focused,
            first,
            _library: events,
        };
        this.load(window, cx);
        this
    }

    /// Loads the versions, and then the page as it is now.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.page.id();
        let versions = self
            .library
            .update(cx, |library, cx| library.versions(id, cx));
        self.list.start(
            versions,
            "Mind could not load the history of the page",
            |this: &mut Self| &mut this.list,
            |this, versions, window, cx| {
                let first = versions
                    .iter()
                    .position(|version| this.first.is_some() && version.id() == this.first);
                this.versions = versions;
                this.select(first.unwrap_or(0), window, cx);
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Selects the version at `index`, and loads its preview. The old preview stays until the new one is
    /// there.
    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.versions.get(index) else {
            return;
        };
        self.selected = index;
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        let text = self.library.read(cx).version(self.page.id(), version.id());
        self.text.start(
            text,
            "Mind could not load the version",
            |this: &mut Self| &mut this.text,
            |this, (title, document), window, cx| this.show(&title, document, window, cx),
            window,
            cx,
        );
        cx.notify();
    }

    /// Shows a version in the preview. All its toggles are open, because the user cannot open them.
    // shortcut: a tabs block shows only its active tab; let the clicks on tabs through when a user looks
    // for an old text in another tab.
    fn show(
        &mut self,
        title: &str,
        document: Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = |block: &Block| {
            block
                .clone()
                .with_kind(block.kind().with_open(true), block.depth())
        };
        let document = Document::new(document.blocks().iter().map(open).collect());
        let mut page = self.page.clone();
        page.set_title(title);
        let note = cx.new(|_| Note::new(page.id(), document, None, 0));
        let library = self.library.clone();
        self.preview = Some(cx.new(|cx| {
            let background = |theme: &Theme| theme.palette().bg_elevated;
            EditorView::new(&page, note, library, background, window, cx).without_backlinks()
        }));
    }

    /// Restores the selected version, and closes the panel.
    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self.versions.get(self.selected).and_then(PageVersion::id) else {
            return;
        };
        self.library.update(cx, |library, cx| {
            library.restore_version(self.page.id(), version, cx);
        });
        window.dispatch_action(Box::new(ClosePanel), cx);
    }

    /// The preview of the selected version, or the reason why there is none.
    fn preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let again = cx.weak_entity();
        // With no list, there is no version to load.
        let (wait, what) = match self.versions.is_empty() {
            true => (self.list.wait, "The history of this page did not load."),
            false => (self.text.wait, "This version did not load."),
        };
        let message = match (wait, &self.preview) {
            (Wait::Failed, _) => what,
            (Wait::Loading, _) => "Loading…",
            (Wait::Nothing, None) => return div().into_any_element(),
            (Wait::Nothing, Some(preview)) => {
                return div()
                    .size_full()
                    .relative()
                    .track_focus(&self.preview_focus)
                    .child(preview.clone())
                    // The cover: the preview is only to read.
                    .child(
                        div()
                            .id("version-cover")
                            .absolute()
                            .inset_0()
                            .block_mouse_except_scroll(),
                    )
                    .into_any_element();
            }
        };
        WaitMessage {
            id: "version-wait",
            text: message.into(),
            again: (wait == Wait::Failed).then(|| {
                let load = move |window: &mut Window, cx: &mut App| {
                    let _ = again.update(cx, |this, cx| {
                        // The button goes away, and ↑ and ↓ must work after it.
                        window.focus(&this.focus, cx);
                        match this.versions.is_empty() {
                            true => this.load(window, cx),
                            false => this.select(this.selected, window, cx),
                        }
                    });
                };
                ("version-load-again", Rc::new(load) as _)
            }),
        }
        .into_any_element()
    }

    /// The rows of the versions in `range`. The list calls it only for the rows on the screen.
    fn rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        range
            .map(|index| {
                let version = &self.versions[index];
                let view = cx.weak_entity();
                let select = move |window: &mut Window, cx: &mut App| {
                    let _ = view.update(cx, |this, cx| this.select(index, window, cx));
                };
                PanelRow {
                    id: ("version", index as u64).into(),
                    icon: None,
                    text: match version.id() {
                        None => "Now".into(),
                        Some(_) => date_time(version.edited()).into(),
                    },
                    // As in the menu of a page: Mind has one user.
                    detail: version.author().unwrap_or("You").to_owned().into(),
                    end: None,
                    select: Some((index == self.selected, Rc::new(select))),
                    tooltip: None,
                }
                .into_any_element()
            })
            .collect()
    }
}

impl Render for PageHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let old = self.selected > 0;
        panel_backdrop("page-history-backdrop", palette).child(
            modal_panel("page-history", palette)
                .key_context(INPUT_CONTEXT)
                .track_focus(&self.focus)
                .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                    this.select(this.selected.saturating_sub(1), window, cx);
                }))
                .on_action(cx.listener(|this, _: &MoveDown, window, cx| {
                    this.select(this.selected + 1, window, cx);
                }))
                // The preview is at the left, but the last part for Tab, thus Tab reaches "Restore".
                .flex_row_reverse()
                .child(
                    div()
                        .flex_none()
                        .w(relative(HISTORY_LIST_SHARE))
                        .max_w(HISTORY_LIST_WIDTH)
                        .h_full()
                        .flex()
                        .flex_col()
                        .bg(palette.bg_chrome)
                        .border_l(BORDER)
                        .border_color(palette.divider)
                        .child(panel_header("Page history", "page-history-close", palette))
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .relative()
                                .child(
                                    uniform_list(
                                        "versions",
                                        self.versions.len(),
                                        cx.processor(|this, range, _, cx| this.rows(range, cx)),
                                    )
                                    .track_scroll(&self.scroll)
                                    .size_full()
                                    .px(SPACE),
                                )
                                .child(scroll_fades(&self.scroll, palette.bg_chrome)),
                        )
                        .when(self.versions.len() == 1, |list| {
                            list.child(
                                div()
                                    .id("no-versions")
                                    .p(SPACE)
                                    .px(SPACE * 2.)
                                    .text_color(palette.content_secondary)
                                    .child("Old versions show here after you change the page.")
                                    .test_support(),
                            )
                        })
                        .child(
                            div().p(SPACE).child(
                                Button::new("version-restore")
                                    .primary()
                                    .w_full()
                                    .label("Restore")
                                    .disabled(!old)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.restore(window, cx)),
                                    ),
                            ),
                        ),
                )
                .child(div().flex_1().min_w_0().h_full().child(self.preview(cx)))
                .test_support(),
        )
    }
}
