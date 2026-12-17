//! What: This file is responsible for testing the colour menu. The test checks a text colour and a
//! highlight on a word, the dark values in a dark theme, "Default", and undo after each pick.
//! Why: a pick must change only the colour that it names, "Default" must remove it, and one
//! ⌘Z must take back one pick.
//! How: it opens a note as the user does, selects a word with the keys, and clicks the colour
//! button of the toolbar and a colour in the menu. It reads the styles from the accessibility
//! description of the row. It changes to the dark mode and reads the highlight of the theme.

use std::time::Duration;

use futures_executor::block_on;
use gpui_kit::{AppContext as _, Rgba, TestAppContext, WindowAppearance, test::TestWindowExt as _};
use mind_core::{Database, PagesService};
use mind_editor::Colour;
use mind_mac::theme::{Theme, ThemeMode, ThemeSettings, highlight_fill};

use crate::{
    styles::styles,
    support::{TempFolder, click, open_app, type_keys, wait_until},
};

/// The index of red and of yellow in `Colour::ALL`, and of "Default".
const DEFAULT: u32 = 0;
const YELLOW: u32 = 4;
const RED: u32 = 9;

#[gpui_kit::test]
fn colour_menu_paints_text_and_undo_takes_each_pick_back(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let service = PagesService::new(&Database::open(&paths.database).unwrap());
    block_on(service.add("Colours", vec!["red word".to_owned()])).unwrap();
    drop(service);
    cx.executor().allow_parking();
    let (window, _) = open_app(paths, cx);
    wait_until(window, cx, |window| {
        window.try_find(("page-row", 0u32)).is_some()
    });
    click(("page-row", 0u32), window, cx);
    wait_until(window, cx, |window| {
        window.try_find(("block", 0u32)).is_some()
    });
    click(("block", 0u32), window, cx);

    // Selects "red", opens the colour menu, and clicks the button `id`. A pause after each
    // pick makes it its own undo group.
    let pick = |id: (&'static str, u32), cx: &mut TestAppContext| {
        type_keys(
            &["cmd-left", "shift-right", "shift-right", "shift-right"],
            "",
            window,
            cx,
        );
        click("format-colours", window, cx);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("format-colours").expanded(), Some(true));
        })
        .unwrap();
        click(id, window, cx);
        cx.executor().advance_clock(Duration::from_secs(2));
    };

    // The red text colour and the yellow highlight both show.
    pick(("colour-text", RED), cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some("red: red text"));
    pick(("colour-highlight", YELLOW), cx);
    let both = Some("red: red text, yellow highlight");
    assert_eq!(styles(0, window, cx).as_deref(), both);

    // A pick closes the menu.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("colour-menu").is_none());
    })
    .unwrap();

    // Esc closes the menu, and the text stays selected with the toolbar over it.
    type_keys(
        &["cmd-left", "shift-right", "shift-right", "shift-right"],
        "",
        window,
        cx,
    );
    click("format-colours", window, cx);
    // The toolbar keeps its own width over the wider menu, with no empty area at its end.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let toolbar = window.find("format-toolbar").bounds().size.width;
        assert!(toolbar < window.find("colour-menu").bounds().size.width);
    })
    .unwrap();
    type_keys(&["escape"], "", window, cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("colour-menu").is_none());
        assert!(window.try_find("format-toolbar").is_some());
    })
    .unwrap();

    // ⌘Z after each pick gives the page before it.
    type_keys(&["cmd-z"], "", window, cx);
    assert_eq!(styles(0, window, cx).as_deref(), Some("red: red text"));
    type_keys(&["cmd-z"], "", window, cx);
    assert_eq!(styles(0, window, cx), None);

    // The dark theme gives the highlight its dark value. The value is written here again, not
    // read from the app, thus a wrong value in the app fails the test.
    pick(("colour-text", RED), cx);
    pick(("colour-highlight", YELLOW), cx);
    assert_eq!(styles(0, window, cx).as_deref(), both);
    cx.update(|cx| {
        let settings = ThemeSettings {
            mode: ThemeMode::Dark,
            ..Theme::global(cx).settings()
        };
        Theme::apply(settings, WindowAppearance::Light, cx);
        let dark = Theme::global(cx).is_dark();
        let fill = highlight_fill(Colour::Yellow, dark).map(|fill| u32::from(fill) >> 8);
        assert_eq!(fill, Some(0xFFCD4B));
        let alpha = highlight_fill(Colour::Yellow, dark).map(|fill: Rgba| fill.a);
        assert_eq!(alpha, Some(0.239));
    });
    assert_eq!(styles(0, window, cx).as_deref(), both);

    // "Default" removes each colour, and ⌘Z gives it back.
    pick(("colour-text", DEFAULT), cx);
    assert_eq!(
        styles(0, window, cx).as_deref(),
        Some("red: yellow highlight")
    );
    pick(("colour-highlight", DEFAULT), cx);
    assert_eq!(styles(0, window, cx), None);
    type_keys(&["cmd-z"], "", window, cx);
    assert_eq!(
        styles(0, window, cx).as_deref(),
        Some("red: yellow highlight")
    );
}
