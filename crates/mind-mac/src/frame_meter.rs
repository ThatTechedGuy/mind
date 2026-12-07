//! What: the frame meter. A small label at the bottom right of the window shows the frame times
//! of the last busy second, and a log keeps them.
//! Why: the app must stay at 120 fps. The meter shows when it does not.
//! How: once a second, the recorder reads the frame times from GPUI Fast. It gives them to
//! this view and writes them to the log. The app has this module only in a build with the
//! `frame-meter` feature.

mod recorder;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{Context, FontFeatures, Task, TestSupportExt as _, Window, div, prelude::*, px};

use crate::theme::{TEXT_SMALL, Theme, WEIGHT_MEDIUM, small_shadow};

pub use recorder::Sample;

/// The red of the content colours. The meter uses it when frames are too slow.
const WARNING: u32 = 0xCF5148;

/// The frame meter of one window. It exists only while the meter is on. To drop it stops the
/// recorder and frees its memory.
///
/// It is a view of its own, thus its update once a second draws only the meter again, not
/// the whole window.
pub struct FrameMeter {
    /// The frame times of the last busy second, or `None` before the first one.
    // `Option` is a value or nothing: `Some(sample)` or `None`.
    sample: Option<Sample>,
    /// The recorder runs while this task exists. No code reads it, thus the `_`.
    _recording: Task<()>,
}

impl FrameMeter {
    /// Makes the frame meter of `window` and starts the recorder, which writes to `log`.
    pub fn new(log: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            sample: None,
            _recording: recorder::record(log, window, cx),
        }
    }

    /// The recorder calls this with the frame times of each busy second.
    fn show(&mut self, sample: Sample, cx: &mut Context<Self>) {
        self.sample = Some(sample);
        cx.notify();
    }
}

impl Render for FrameMeter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Theme::global(cx).palette();
        let text = match &self.sample {
            Some(sample) => format!(
                "{:.0}% under 8.3 ms · p95 {:.1} ms · max {:.1} ms · {}",
                sample.under_budget_percent, sample.p95_ms, sample.max_ms, sample.display
            ),
            None => "Waiting for frames".to_owned(),
        };
        // The goal is 95% of frames under 8.3 ms. Under that, the text is red.
        let slow = self
            .sample
            .as_ref()
            .is_some_and(|sample| sample.under_budget_percent < 95.);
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
            .child(text)
            .test_support()
    }
}
