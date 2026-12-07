//! What: the frame meter. A small label at the bottom right of the window shows the refresh
//! rate of the screen and the frames per second of the app, and a log keeps the frame times.
//! Why: the app must stay at 120 fps. The meter shows when it does not.
//! How: once a second, the recorder reads the frame times from GPUI Fast. It gives this view
//! the refresh rate and the frame count of that second, and writes the frame times to the log.
//! The app has this module only in a build with the `frame-meter` feature.

mod recorder;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{Context, FontFeatures, Task, TestSupportExt as _, Window, div, prelude::*, px};

use crate::theme::{TEXT_SMALL, Theme, WEIGHT_MEDIUM, small_shadow};

/// The red of the content colours. The meter uses it when frames are too slow.
const WARNING: u32 = 0xCF5148;

/// What the meter shows for one second.
#[derive(Clone, Copy, PartialEq)]
struct Reading {
    /// The refresh rate of the screen in hertz, or `None` when macOS does not give it.
    hertz: Option<u32>,
    /// The frames that the window drew in the last second. It is 0 when the window is idle,
    /// because the app draws a frame only when something changes.
    fps: u32,
    /// `true` when fewer than 95% of the frames took less than 8.3 ms, the time of one frame
    /// on a 120 Hz screen. Then the text is red.
    slow: bool,
}

/// The frame meter of one window. It exists only while the meter is on. To drop it stops the
/// recorder and frees its memory.
///
/// It is a view of its own, thus its update once a second draws only the meter again, not
/// the whole window.
pub struct FrameMeter {
    /// What the meter shows now.
    reading: Reading,
    /// The recorder runs while this task exists. No code reads it, thus the `_`.
    _recording: Task<()>,
}

impl FrameMeter {
    /// Makes the frame meter of `window` and starts the recorder, which writes to `log`.
    pub fn new(log: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            // The refresh rate is known at once. The first frame count comes after one second.
            reading: Reading {
                hertz: recorder::hertz(window, cx),
                fps: 0,
                slow: false,
            },
            _recording: recorder::record(log, window, cx),
        }
    }

    /// The recorder calls this once a second. The meter draws again only when its text or
    /// colour changes, thus an idle window stays idle.
    fn show(&mut self, reading: Reading, cx: &mut Context<Self>) {
        if reading != self.reading {
            self.reading = reading;
            cx.notify();
        }
    }
}

impl Render for FrameMeter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let Reading { hertz, fps, slow } = self.reading;
        let hertz = hertz.map_or_else(|| "?".to_owned(), |hertz| hertz.to_string());
        let text = format!("{hertz} Hz · {fps} fps");
        div()
            .id("frame-meter")
            .absolute()
            .right(px(12.))
            .bottom(px(12.))
            // A floating pill, as the help button at the bottom right of Notion.
            .h(px(28.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded_full()
            .bg(palette.bg_elevated)
            .border_1()
            .border_color(palette.divider)
            .shadow(small_shadow())
            .text_size(TEXT_SMALL)
            .font_weight(WEIGHT_MEDIUM)
            // `tnum` gives all digits the same width, thus the label does not move when the
            // numbers change.
            .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .text_color(if slow {
                gpui_kit::rgb(WARNING)
            } else {
                palette.content_secondary
            })
            .child(text.clone())
            .test_support()
            // VoiceOver reads the label, and the tests read the text from it.
            .aria_label(text)
    }
}
