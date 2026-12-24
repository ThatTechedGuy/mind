//! What: This file is responsible for the props of the row of tabs and of the bar above the open
//! note.
//! Why: the two bars are components, thus the view gives them the data and the callbacks.
//! How: methods of `TabsView` that make a `TabBar` and a `PageBar` with weak handles to
//! the view.

use gpui_kit::Pixels;

use super::*;
use crate::app::commands::OpenPageHistory;

impl TabsView {
    /// The row of tabs. Its clicks call back into this view.
    pub(super) fn tab_bar(&self, cx: &mut Context<Self>) -> TabBar {
        let tabs = self
            .tabs
            .iter()
            .map(|tab| TabItem {
                title: match tab.page.as_ref().map(|page| page.title()) {
                    None if tab.library_screen.is_some() => "Library",
                    None => "New tab",
                    Some(title) => shown_title(title),
                }
                .to_owned(),
                library: tab.library_screen.is_some(),
                note: tab.page.is_some(),
            })
            .collect();
        // A weak handle does not keep this view alive.
        let (activate, close, new_tab, open_menu) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        TabBar {
            tabs,
            active: self.active,
            left: self.left,
            on_activate: Rc::new(move |index, _, cx| {
                let _ = activate.update(cx, |this, cx| this.activate(index, cx));
            }),
            on_close: Rc::new(move |index, _, cx| {
                let _ = close.update(cx, |this, cx| {
                    this.close(index, cx);
                });
            }),
            on_new_tab: Rc::new(move |_, cx| {
                let _ = new_tab.update(cx, |this, cx| this.new_tab(cx));
            }),
            menu: self
                .tab_menu
                .as_ref()
                .map(|open| (open.index, open.menu.clone())),
            on_open_menu: Rc::new(move |index, window, cx| {
                let _ = open_menu.update(cx, |this, cx| this.open_tab_menu(index, window, cx));
            }),
        }
    }

    /// The bar of the active tab, `width` wide. The tab of the Library shows only the arrows and
    /// "Library". A tab with no note shows only the arrows.
    pub(super) fn page_bar(&self, width: Pixels, cx: &mut Context<Self>) -> PageBar {
        let tab = &self.tabs[self.active];
        let content = match (&tab.library_screen, &tab.page) {
            (Some(_), _) => PageBarContent::Library,
            (None, Some(_)) => PageBarContent::Page(tab.path.clone(), tab.edited),
            (None, None) => PageBarContent::Empty,
        };
        // The arrows and the menu call back into this view. A weak handle does not keep the view
        // alive.
        let (view, arrows) = (cx.entity().downgrade(), cx.entity().downgrade());
        PageBar {
            content,
            width,
            can_go_back: tab.history.can_go(HistoryStep::Back),
            can_go_forward: tab.history.can_go(HistoryStep::Forward),
            on_go: Rc::new(move |step, window, cx| {
                let _ = arrows.update(cx, |this, cx| this.go(step, window, cx));
            }),
            on_open: Self::on_open_in_path(Self::open, cx),
            on_history: tab
                .page
                .as_ref()
                .filter(|page| !page.is_database())
                .map(|page| {
                    let id = page.id();
                    Rc::new(move |window: &mut Window, cx: &mut App| {
                        window.dispatch_action(Box::new(OpenPageHistory(id, None)), cx);
                    }) as _
                }),
            on_trash: Rc::new(move |_, cx| {
                let _ = view.update(cx, |this, cx| this.trash_active(cx));
            }),
        }
    }
}
