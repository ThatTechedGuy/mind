//! What: the test of the frame meter: on at the start, and its switch in Settings → Diagnostics.
//! Why: the user turns the meter off and on there, and off must remove it.
//! How: it opens the app, checks the meter and its log, clicks the switch two times, then
//! changes the tab and closes the settings.

use std::{fs, time::Duration};

use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext,
    test::{TestAppContextExt as _, TestWindowExt as _},
};

use crate::common::{TempFolder, open_app};

#[gpui_kit::test]
async fn shows_the_frame_meter_and_turns_it_off_and_on(cx: &mut TestAppContext) {
    let folder = TempFolder::new();
    let paths = folder.paths();
    let (window, _) = open_app(paths.clone(), cx);

    // The meter shows at the bottom right of the page when the app opens.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let page = window.find("page").bounds();
        let meter = window.find("frame-meter");
        assert!(meter.visible());
        assert!(meter.bounds().left() > page.center().x);
        assert!(meter.bounds().top() > page.center().y);
    })
    .unwrap();

    // The recorder starts its log with the Mac model.
    cx.wait_for(window, Duration::from_secs(5), |_, _| {
        fs::read_to_string(&paths.frame_log).is_ok_and(|log| log.contains("Mac: "))
    })
    .await;
    let log = fs::read_to_string(&paths.frame_log).unwrap();
    assert!(log.starts_with("# Mind frame meter."), "the log is: {log}");

    // The switch in the settings turns the meter off, then on again.
    click("open-settings", window, cx);
    click("tab-diagnostics", window, cx);
    click("frame-meter-switch", window, cx);
    assert!(!meter_shows(window, cx));
    click("frame-meter-switch", window, cx);
    assert!(meter_shows(window, cx));

    // The switch has the focus now. When the tab changes, the switch goes away, and the window
    // must take the focus back. Without it, the close button sends its command to nothing.
    click("tab-appearance", window, cx);
    click("settings-close", window, cx);
    let settings_shows = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window
                .try_find("settings")
                .is_some_and(|panel| panel.visible())
        })
        .unwrap();
    assert!(!settings_shows);
}

/// Clicks an element. A click sends a command, which GPUI runs after the update.
fn click(id: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.click(id, cx))
        .unwrap();
}

/// Returns `true` when the frame meter shows.
fn meter_shows(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .try_find("frame-meter")
            .is_some_and(|meter| meter.visible())
    })
    .unwrap()
}
