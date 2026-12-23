//! What: This file is responsible for testing links. The test checks that ⌘K and Enter give the
//! selected words a link, that a click opens it, that ⌘K shows its address, that "Remove link"
//! removes it, and that a click on a `file:` link opens nothing. It also checks that the keys that
//! the field does not use do not change the note.
//! Why: a typed address with no scheme must get "https://", and Mind must open only web and
//! mail addresses, not a file.
//! How: it opens a note as the user does, selects words with the keys, and types in the link
//! field. It reads the styles from the accessibility description of the row, and the address
//! that the app opened from the test platform. A click goes on the first character of the text,
//! just right of the block handle.

use futures_executor::block_on;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext, point, px, test::TestWindowExt as _,
};
use mind_core::{Database, PagesService};

use crate::{
    styles::styles,
    support::{TempFolder, click, label, open_app, type_keys, wait_until},
};

/// Selects the first `chars` characters of block `block`, presses ⌘K, and waits for the link
/// field. Returns the address that the field shows.
fn open_field(
    block: u32,
    chars: usize,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> String {
    click(("block", block), window, cx);
    let mut keys = vec!["cmd-left"];
    keys.extend(std::iter::repeat_n("shift-right", chars));
    keys.push("cmd-k");
    type_keys(&keys, "", window, cx);
    wait_until(window, cx, |window| window.try_find("link-field").is_some());
    cx.update_window(window, |_, window, _| label(window, "link-field"))
        .unwrap()
        .unwrap_or_default()
}

/// Types `address` in the link field and presses Enter.
fn enter_address(address: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    type_keys(&[], address, window, cx);
    type_keys(&["enter"], "", window, cx);
}

/// Clicks the first character of block `block`.
pub fn click_text(block: u32, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find(("block", block)).bounds();
        let handle = window.find(("block-handle", block)).bounds();
        let at = point(handle.right() - row.left() + px(3.), row.size.height / 2.);
        window.click_at(("block", block), at, cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn links_open_only_web_addresses_and_remove(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    let texts = ["Mind notes here", "file"].map(str::to_owned);
    block_on(service.add("Links", texts.to_vec())).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 1u32)).is_some()
    });

    // ⌘K, "example.com", and Enter give the two words the link with "https://".
    assert_eq!(open_field(0, 10, window, cx), "");
    enter_address("example.com", window, cx);
    let linked = Some("Mind notes: link https://example.com");
    assert_eq!(styles(0, window, cx).as_deref(), linked);

    // Backspace and ⌘Z in the empty field change nothing in the note: not the selected word,
    // and not the link before.
    open_field(1, 4, window, cx);
    type_keys(&["backspace", "cmd-z"], "", window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), linked);
    cx.update_window(window, |_, window, _| {
        assert_eq!(label(window, ("block", 1u32)).as_deref(), Some("file"));
    })
    .unwrap();

    // A click on a `file:` link opens nothing.
    enter_address("file:///etc/hosts", window, cx);
    assert_eq!(
        styles(1, window, cx).as_deref(),
        Some("file: link file:///etc/hosts")
    );
    click_text(1, window, cx);
    assert_eq!(cx.opened_url(), None);

    // A click on the web link opens it.
    click_text(0, window, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));

    // ⌘K on the link shows its address, and "Remove link" makes the text plain.
    assert_eq!(open_field(0, 10, window, cx), "https://example.com");
    click("link-remove", window, cx);
    assert_eq!(styles(0, window, cx), None);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("link-field").is_none());
    })
    .unwrap();
}
