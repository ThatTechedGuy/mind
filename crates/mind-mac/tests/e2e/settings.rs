//! What: This file is responsible for testing the settings: change the name in the Profile tab,
//! change the theme, and close them.
//! Why: the settings are the only way to change the name and the theme.
//! How: it clicks the sidebar row, the name field, each kind of theme card, and the close
//! button, and types a name, as the user does. Then a second app on the same files must show
//! the same theme.

use futures_executor::block_on;
use gpui_kit::{
    AppContext as _, ScrollDelta, TestAppContext, point, px, rgb, test::TestWindowExt as _,
};
use mind_core::{Database, PeopleService};
use mind_mac::theme::{PAPER_FONTS, Texture, Theme, ThemeMode};

use crate::support::{TempFolder, label, open_app, wait_until};

/// The place of "Didot" in the menu of a font.
const DIDOT: usize = 8;

#[gpui_kit::test]
fn changes_the_theme_in_the_settings(
    cx: &mut TestAppContext,
    restart: &mut TestAppContext,
    upgrade: &mut TestAppContext,
) {
    let folder = TempFolder::new();
    // The store thread can answer while the test runs, such as when other tests make the
    // computer slow.
    cx.executor().allow_parking();
    let (window, _) = open_app(folder.paths(), cx);

    // A click sends a command. GPUI runs it after the update, thus each click is its own update.
    // As the user does, the click first scrolls the settings until the element shows. The
    // centre of the panel is on its scroll area.
    let click = |id: &str, cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let panel = window.try_find("settings");
            if let (Some(target), Some(panel)) = (window.try_find(id.to_owned()), panel)
                && !target.visible()
            {
                let delta = panel.bounds().center().y - target.bounds().center().y;
                window.scroll("settings", ScrollDelta::Pixels(point(px(0.), delta)), cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.click(id.to_owned(), cx))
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
    // The expected colours are written here again, not read from the app, thus a wrong
    // colour in the app fails the test.
    let assert_theme = |cx: &mut TestAppContext, mode, name, bg_base, dark| {
        cx.update(|cx| {
            let theme = Theme::global(cx);
            assert_eq!(theme.settings().mode, mode);
            assert_eq!(theme.variant().name, name);
            assert_eq!(theme.palette().bg_base, rgb(bg_base));
            assert_eq!(gpui_kit::component::Theme::global(cx).is_dark(), dark);
        });
    };

    // With no preferences file, the app follows macOS with the Mind themes. The test window
    // has a light appearance, thus the light theme shows.
    assert_theme(cx, ThemeMode::System, "Mind Light", 0xFFFDF8, false);

    assert!(!settings_visible(cx));
    click("open-settings", cx);
    assert!(settings_visible(cx));
    click("tab-appearance", cx);

    click("theme-dark", cx);
    assert_theme(cx, ThemeMode::Dark, "Mind Dark", 0x0F1318, true);

    // A paper theme writes in serif fonts and draws the grain of newsprint over the app.
    click("theme-typewriter-paper-dark", cx);
    assert_theme(cx, ThemeMode::Dark, "Typewriter Paper Dark", 0x1D1B17, true);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.fonts().body, "Georgia");
        assert_eq!(theme.fonts().heading, "Baskerville");
        assert_eq!(theme.texture(), Some(Texture::PaperGrain));
    });

    // The user can change the fonts of the paper themes, use the system font in the sidebar,
    // and reset all of them. The sidebar has the typewriter font at the start.
    let fonts = |cx: &mut TestAppContext| cx.update(|cx| Theme::global(cx).fonts());
    assert_eq!(fonts(cx).sidebar(), "American Typewriter");
    click("paper-system-sidebar", cx);
    assert_eq!(fonts(cx).sidebar(), ".SystemUIFont");
    click("paper-font-body", cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.within("popup-menu").click(DIDOT, cx);
    })
    .unwrap();
    assert_eq!(fonts(cx).body, "Didot");

    // The pointer on a font shows it at once, but does not save it. Escape closes the menu
    // and shows the saved font again.
    click("paper-font-heading", cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The menu opens beside its button, never over it.
        let button = window.find("paper-font-heading").bounds();
        let menu = window.find("popup-menu").bounds();
        assert!(
            menu.top() >= button.bottom() || menu.bottom() <= button.top(),
            "the menu {menu:?} covers its button {button:?}"
        );
        window.within("popup-menu").hover(DIDOT, cx);
    })
    .unwrap();
    assert_eq!(fonts(cx).heading, "Didot");
    cx.update(|cx| {
        assert_eq!(
            Theme::global(cx).settings().paper_fonts.heading,
            "Baskerville"
        )
    });
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(fonts(cx).heading, "Baskerville");

    click("paper-fonts-reset", cx);
    assert_eq!(fonts(cx), PAPER_FONTS);
    // This change stays for the restart at the end.
    click("paper-system-sidebar", cx);

    // A dark theme in dark mode shows at once.
    click("theme-gruvbox-dark", cx);
    assert_theme(cx, ThemeMode::Dark, "Gruvbox Dark", 0x282828, true);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.fonts().body, ".SystemUIFont");
        assert_eq!(theme.texture(), None);
    });

    // A light theme in dark mode changes the mode to light, thus the user sees the theme.
    click("theme-notion-light", cx);
    assert_theme(cx, ThemeMode::Light, "Notion Light", 0xFFFFFF, false);

    // System mode keeps the selected light theme.
    click("theme-system", cx);
    assert_theme(cx, ThemeMode::System, "Notion Light", 0xFFFFFF, false);

    // The side peek has a background a little different from the page, until the switch
    // turns that off. A change of the theme keeps the choice.
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert!(theme.side_peek_tinted());
        assert_eq!(theme.side_peek_background(), rgb(0xFBFBFA));
    });
    click("side-peek-tint-switch", cx);
    click("theme-ayu-light", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert!(!theme.side_peek_tinted());
        assert_eq!(theme.side_peek_background(), rgb(0xFCFCFC));
    });

    // Pink and the strong red are themes as all the others.
    click("theme-dark", cx);
    click("theme-red-dark", cx);
    assert_theme(cx, ThemeMode::Dark, "Red Dark", 0x240A09, true);
    cx.update(|cx| assert_eq!(Theme::global(cx).palette().accent, rgb(0xDA1710)));
    click("theme-pink-light", cx);
    assert_theme(cx, ThemeMode::Light, "Pink Light", 0xFFF7FB, false);

    // "Shuffle now" picks a different theme of each appearance, and keeps the mode.
    click("theme-shuffle", cx);
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.settings().mode, ThemeMode::Light);
        assert!(!theme.is_dark());
        assert_ne!(theme.settings().light.name, "Pink Light");
        assert_ne!(theme.settings().dark.name, "Red Dark");
    });

    // With the random theme on, each start picks other themes, and saves them.
    click("random-theme-switch", cx);
    let before = cx.update(|cx| Theme::global(cx).settings());
    assert!(before.random);

    // A click in the panel keeps it open. The close button closes it.
    click("settings", cx);
    assert!(settings_visible(cx));
    click("settings-close", cx);
    assert!(!settings_visible(cx));

    // The settings are in the preferences file, thus the next start shows the same theme.
    // With the random theme on, they are other themes than before the restart.
    open_app(folder.paths(), restart);
    restart.update(|cx| {
        let settings = Theme::global(cx).settings();
        assert_eq!(settings.mode, ThemeMode::Light);
        assert!(settings.random);
        assert!(!settings.side_peek_tinted);
        assert!(settings.paper_fonts.system_sidebar);
        assert_ne!(settings.light.id, before.light.id);
        assert_ne!(settings.dark.id, before.dark.id);
    });
    let saved = std::fs::read_to_string(folder.paths().preferences).unwrap();
    restart.update(|cx| {
        let settings = Theme::global(cx).settings();
        assert!(saved.contains(&format!("light_theme = {}", settings.light.id)));
        assert!(saved.contains("random_theme = true"));
    });

    // A preferences file from 0.2.0 with a Crimson theme opens with the Red theme.
    let old = TempFolder::new();
    std::fs::write(
        old.paths().preferences,
        "theme_mode = dark\ndark_theme = crimson-dark\n",
    )
    .unwrap();
    open_app(old.paths(), upgrade);
    assert_theme(upgrade, ThemeMode::Dark, "Red Dark", 0x240A09, true);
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
