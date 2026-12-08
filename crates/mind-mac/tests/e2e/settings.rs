//! What: the tests of the settings: change the name in the Profile tab, change the theme, and
//! close them.
//! Why: the settings are the only way to change the name and the theme.
//! How: it clicks the sidebar row, the name field, each theme card, and the close button, and
//! types a name, as the user does.

use futures_executor::block_on;
use gpui_kit::{AppContext as _, TestAppContext, rgb, test::TestWindowExt as _};
use mind_core::{Database, PeopleService};
use mind_mac::theme::{Theme, ThemeChoice};

use crate::support::{TempFolder, label, open_app, wait_until};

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
    click("tab-appearance", cx);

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

    // The side peek has a background a little different from the page, until the switch
    // turns that off. A change of the theme keeps the choice.
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert!(theme.side_peek_tinted());
        assert_eq!(theme.side_peek_background(), rgb(0xFBFBFA));
    });
    click("side-peek-tint-switch", cx);
    click("theme-light", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert!(!theme.side_peek_tinted());
        assert_eq!(theme.side_peek_background(), rgb(0xFFFFFF));
    });
    click("side-peek-tint-switch", cx);
    cx.update(|cx| assert!(Theme::global(cx).side_peek_tinted()));

    // A click in the panel keeps it open. The close button closes it.
    click("settings", cx);
    assert!(settings_visible(cx));
    click("settings-close", cx);
    assert!(!settings_visible(cx));
}

#[gpui_kit::test]
fn changes_the_name_in_the_profile(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    // The database answers from its own thread.
    cx.executor().allow_parking();
    let (window, _) = open_app(paths.clone(), cx);

    // The settings open on the Profile tab. A click in the name field and the name the user
    // types go to the database.
    cx.update_window(window, |_, window, cx| window.click("open-settings", cx))
        .unwrap();
    cx.update_window(window, |_, window, cx| window.click("profile-name", cx))
        .unwrap();
    cx.update_window(window, |_, window, cx| window.input("Ada", cx))
        .unwrap();
    wait_until(window, cx, |window| {
        label(window, "profile-name").as_deref() == Some("Ada")
    });

    // The name is in the file, thus it stays after a restart.
    let people = PeopleService::new(&Database::open(&paths.database).unwrap());
    let saved = || block_on(people.me()).unwrap().name().to_owned();
    for _ in 0..200 {
        if saved() == "Ada" {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the name in the file is {:?}", saved());
}
