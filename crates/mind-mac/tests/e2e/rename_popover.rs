//! What: This file is responsible for testing the rename popover. "Rename" in the menu of a row
//! opens it, with the icon of the note and its title. The test also does a double-click rename in
//! the row first.
//! Why: each key in the popover must change the title at once in each place: the sidebar row,
//! the tab, the bar, and the title on the page. A picked icon must show in the sidebar row and
//! the popover only, and the title and the icon must still be there after the app closes.
//! How: it double-clicks the row and types. Then it opens the menu with the `…` button, clicks
//! "Rename", and types one key at a time, and reads all four places after each key. It ends
//! the popover with Enter, with Esc, and with a click outside. It picks an emoji, a line icon
//! from the "Icons" tab, removes the icon, and picks another. Then it closes the app and reads
//! the database.

use futures_executor::block_on;
use gpui_kit::{AnyWindowHandle, AppContext as _, TestAppContext, test::TestWindowExt as _};
use mind_core::{Database, PagesService};

use crate::{
    row_menu::RENAME,
    support::{TempFolder, click, label, open_app, wait_for_pages, wait_until},
};

/// The places of two emoji in the icon picker: 🚀 and 📝.
const ROCKET: u32 = 67;
const MEMO: u32 = 50;
/// The place of the notebook in the "Icons" tab of the icon picker.
const NOTEBOOK: u32 = 1;

/// Waits until the sidebar row, the tab, the bar, and the page all show `title`.
fn wait_for_title(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        [
            label(window, ("page-row", 0u32)),
            label(window, ("tab", 0u32)),
            label(window, "header-title"),
            label(window, "page-title"),
        ]
        .iter()
        .all(|shown| shown.as_deref() == Some(title))
    });
}

/// Waits until the sidebar row shows `icon`, or the page icon for `None`. The icon never shows
/// in the tab, in the bar, or above the title.
fn wait_for_icon(icon: Option<&str>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until(window, cx, |window| {
        label(window, ("page-row-icon", 0u32)).as_deref() == Some(icon.unwrap_or(""))
    });
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(("tab-icon", 0u32)).is_none());
        assert!(window.try_find("header-icon").is_none());
        assert!(window.try_find("page-icon").is_none());
    })
    .unwrap();
}

/// Opens the menu of the first row with its `…` button, and clicks "Rename".
pub fn open_popover(window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.click(("row-menu", 0u32), cx);
        window.render_frame(cx);
        window.within("popup-menu").click(RENAME, cx);
    })
    .unwrap();
    wait_until(window, cx, |window| {
        window.try_find("rename-title").is_some() && window.try_find("popup-menu").is_none()
    });
}

/// Clicks the icon button of the popover, then the tab `tab` of the icon picker, then the
/// element `id` in it.
fn pick(
    tab: &'static str,
    id: impl Into<gpui_kit::ElementId>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    click("rename-icon", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("icon-picker").is_some()
    });
    click(tab, window, cx);
    let id = id.into();
    wait_until(window, cx, |window| window.try_find(id.clone()).is_some());
    click(id, window, cx);
}

#[gpui_kit::test]
fn the_rename_popover_changes_the_title_and_the_icon_everywhere(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Plans", vec!["Text.".to_owned()])).unwrap();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_for_title("Plans", window, cx);
    wait_for_icon(None, window, cx);

    // A double-click on the row renames the note in the row, and opens no popover.
    cx.update_window(window, |_, window, cx| {
        window.double_click(("page-row", 0u32), cx);
        window.render_frame(cx);
        assert!(window.try_find("rename-title").is_none());
        window.input("Trip", cx);
        window.press("enter", cx);
    })
    .unwrap();
    wait_for_title("Trip", window, cx);

    // "Rename" in the menu opens the popover with the title selected. Each key shows at once
    // in each place.
    open_popover(window, cx);
    let mut typed = String::new();
    for key in "Kyoto".chars() {
        typed.push(key);
        cx.update_window(window, |_, window, cx| window.input(&key.to_string(), cx))
            .unwrap();
        wait_for_title(&typed, window, cx);
        cx.update_window(window, |_, window, _| {
            assert_eq!(
                label(window, "rename-title").as_deref(),
                Some(typed.as_str())
            );
        })
        .unwrap();
    }

    // Enter closes the popover and keeps the title.
    cx.update_window(window, |_, window, cx| window.press("enter", cx))
        .unwrap();
    wait_until(window, cx, |window| {
        window.try_find("rename-title").is_none()
    });
    wait_for_title("Kyoto", window, cx);

    // Esc closes the popover and puts back the title from before it.
    open_popover(window, cx);
    cx.update_window(window, |_, window, cx| window.input("Oops", cx))
        .unwrap();
    wait_for_title("Oops", window, cx);
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    wait_until(window, cx, |window| {
        window.try_find("rename-title").is_none()
    });
    wait_for_title("Kyoto", window, cx);

    // A pick in the icon picker sets the icon at once, and the title input keeps the focus.
    open_popover(window, cx);
    pick("emoji-tab", ("icon-choice", ROCKET), window, cx);
    wait_for_icon(Some("🚀"), window, cx);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find("icon-picker").is_none());
        assert_eq!(label(window, "rename-icon-image").as_deref(), Some("🚀"));
    })
    .unwrap();

    // The "Icons" tab gives a line icon of the app, in the same places.
    pick("icons-tab", ("line-icon-choice", NOTEBOOK), window, cx);
    wait_for_icon(Some("icon:notebook"), window, cx);

    // "Remove" gives back the page icon.
    pick("icons-tab", "remove-icon", window, cx);
    wait_for_icon(None, window, cx);

    // A click outside closes the popover. The new icon stays.
    pick("emoji-tab", ("icon-choice", MEMO), window, cx);
    wait_for_icon(Some("📝"), window, cx);
    click("page-title", window, cx);
    wait_until(window, cx, |window| {
        window.try_find("rename-title").is_none()
    });
    wait_for_title("Kyoto", window, cx);

    // The title and the icon are in the file, thus they are there after a restart.
    cx.update_window(window, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    wait_for_pages(&service, |pages| {
        let saved = pages.iter().map(|page| (page.title(), page.icon()));
        saved.eq([("Kyoto", Some("📝"))])
    });
}
