//! What: the test of the frame meter: on at the start with the refresh rate and the frames per
//! second, and its switch in Settings → Diagnostics.
//! Why: the user reads the two numbers on the meter, and turns it off and on in the settings.
//! Off must remove it.
//! How: it opens the app, checks the meter text and the log, draws frames for one second and
//! checks the count, clicks the switch two times, then changes the tab and closes the settings.

use std::{fs, time::Duration};

use gpui_kit::{
    AnyWindowHandle, AppContext as _, TestAppContext,
    test::{TestAppContextExt as _, TestWindowExt as _},
};

use crate::support::{TempFolder, open_app};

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
        // The test screen has 60 Hz. The window has drawn no frames yet.
        assert_eq!(meter.label(), Some("60 Hz · 0 fps"));
    })
    .unwrap();

    // The recorder starts its log with the Mac model.
    cx.wait_for(window, Duration::from_secs(5), |_, _| {
        fs::read_to_string(&paths.frame_log).is_ok_and(|log| log.contains("Mac: "))
    })
    .await;
    let log = fs::read_to_string(&paths.frame_log).unwrap();
    assert!(log.starts_with("# Mind frame meter."), "the log is: {log}");

    // `wait_for` draws one frame each 10 ms of test time, thus the window runs at 100 fps.
    cx.wait_for(window, Duration::from_secs(3), |window, _| {
        window.find("frame-meter").label() != Some("60 Hz · 0 fps")
    })
    .await;
    let text = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window
                .find("frame-meter")
                .label()
                .unwrap_or_default()
                .to_owned()
        })
        .unwrap();
    // A frame at each end of the second can count, thus 99 to 101.
    let fps: u32 = text
        .strip_prefix("60 Hz · ")
        .and_then(|rest| rest.strip_suffix(" fps"))
        .and_then(|fps| fps.parse().ok())
        .unwrap_or_else(|| panic!("the meter shows: {text}"));
    assert!((99..=101).contains(&fps), "the meter shows: {text}");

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
