//! What: the test of the settings: open them, change the theme, and close them.
//! Why: the settings are the only way to change the theme.
//! How: it clicks the sidebar row, each theme card, and the close button, as the user does.

use gpui_kit::{AppContext as _, TestAppContext, rgb, test::TestWindowExt as _};
use mind_mac::theme::{Theme, ThemeChoice};

use crate::common::{TempFolder, open_app};

#[gpui_kit::test]
fn changes_the_theme_in_the_settings(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let (window, _) = open_app(folder.paths(), cx);

    // A click sends a command. GPUI runs it after the update, thus each click is its own update.
    let click = |id: &'static str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.click(id, cx))
            .unwrap();
    };
    let settings_visible = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window
                .try_find("settings")
                .is_some_and(|panel| panel.visible())
        })
        .unwrap()
    };

    assert!(!settings_visible(cx));
    click("open-settings", cx);
    assert!(settings_visible(cx));

    // The expected colours are written here again, not read from the app, thus a wrong
    // colour in the app fails the test.
    click("theme-dark", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.choice(), ThemeChoice::Dark);
        assert_eq!(theme.palette().bg_base, rgb(0x191919));
        assert_eq!(theme.palette().bg_chrome, rgb(0x202020));
        assert_eq!(theme.palette().content_primary, rgb(0xF0EFED));
        assert!(gpui_kit::component::Theme::global(cx).is_dark());
    });

    click("theme-light", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.choice(), ThemeChoice::Light);
        assert_eq!(theme.palette().bg_base, rgb(0xFFFFFF));
        assert_eq!(theme.palette().bg_chrome, rgb(0xFBFBFA));
        assert_eq!(theme.palette().content_primary, rgb(0x2C2C2B));
        assert!(!gpui_kit::component::Theme::global(cx).is_dark());
    });

    // The test window has a light appearance, thus the system theme is light here.
    click("theme-system", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.choice(), ThemeChoice::System);
        assert!(!theme.is_dark());
    });

    // A click in the panel keeps it open. The close button closes it.
    click("settings", cx);
    assert!(settings_visible(cx));
    click("settings-close", cx);
    assert!(!settings_visible(cx));
}
