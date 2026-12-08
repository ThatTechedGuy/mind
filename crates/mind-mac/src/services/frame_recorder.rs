//! What: the frame recorder. It reads the frame times of a window once a second, gives the
//! frame meter the refresh rate and the frames per second, and writes the frame times to a log
//! file. The app has this module only in a build with the `frame-meter` feature.
//! Why: the label on the screen changes each second. A log keeps the numbers, with the Mac
//! that made them.
//! How: one header line with the Mac model, then one line for each busy second.
//!
//! The goal is 95% of frames under 8.3 ms, the time of one frame on a 120 Hz screen.
//! Thus each line gives the share of frames under that time, and the slowest frames.

use std::{
    fs::{self, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gpui_kit::{
    App, AppContext as _, AsyncWindowContext, Context, FrameDurationSnapshot, Task, Window,
};

/// The time between two readings.
const INTERVAL: Duration = Duration::from_secs(1);

/// The time of one frame on a 120 Hz screen, in nanoseconds.
const BUDGET_NANOS: u64 = 8_333_333;

/// What the meter shows for one second.
#[derive(Clone, Copy, PartialEq)]
pub struct Reading {
    /// The refresh rate of the screen in hertz, or `None` when macOS does not give it.
    pub hertz: Option<u32>,
    /// The frames that the window drew in the last second. It is 0 when the window is idle,
    /// because the app draws a frame only when something changes.
    pub fps: u32,
    /// `true` when fewer than 95% of the frames took less than 8.3 ms, the time of one frame
    /// on a 120 Hz screen. Then the text is red.
    pub slow: bool,
}

/// The frame times of one busy second, for the log.
struct Sample {
    /// The number of frames that the window drew.
    frames: u64,
    /// The share of frames that took less than 8.3 ms, from 0 to 100.
    under_budget_percent: f64,
    /// Half of the frames took less time than this.
    p50_ms: f64,
    /// 95% of the frames took less time than this.
    p95_ms: f64,
    /// 99% of the frames took less time than this.
    p99_ms: f64,
    /// The slowest frame.
    max_ms: f64,
    /// Frames that missed the refresh of the screen.
    late: u64,
    /// The refresh rate of the screen, such as "120 Hz", or "unknown Hz".
    display: String,
}

/// Starts to record the frames of `window`, and gives each reading to `show` on the view of
/// `cx`. It stops when the task is dropped, the view is gone, or the window closes.
pub fn record<V: 'static>(
    log: PathBuf,
    window: &Window,
    cx: &mut Context<V>,
    show: fn(&mut V, Reading, &mut Context<V>),
) -> Task<()> {
    // An `async` block can wait (`.await`) without blocking the UI thread.
    cx.spawn_in(window, async move |view, cx| {
        // `sysctl` and the disk are slow, thus they run on a background thread.
        let header = cx.background_spawn(async { header_line() }).await;
        append(&log, header, cx).await;

        // The clock of the executor, not of the system, thus tests can move it forward.
        let clock = cx.background_executor().clone();
        // `let Ok(x) = ... else { return }` stops the recorder when the window is closed.
        let Ok(mut previous) = cx.update(|window, _| window.frame_duration_snapshot()) else {
            return;
        };
        let mut previous_time = clock.now();
        loop {
            clock.timer(INTERVAL).await;
            let Ok((current, hertz)) =
                cx.update(|window, cx| (window.frame_duration_snapshot(), hertz(window, cx)))
            else {
                return;
            };
            let now = clock.now();
            // A second with one frame or none counts as idle. When the window is idle, that
            // one frame is the meter's own update, and to count it would draw one more frame
            // each second.
            let busy = sample(&previous, &current, hertz).filter(|sample| sample.frames > 1);
            let reading = Reading {
                hertz,
                // The timer can fire a little late, thus divide by the real time.
                fps: busy.as_ref().map_or(0, |sample| {
                    (sample.frames as f64 / (now - previous_time).as_secs_f64()).round() as u32
                }),
                slow: busy
                    .as_ref()
                    .is_some_and(|sample| sample.under_budget_percent < 95.),
            };
            if let Some(sample) = &busy {
                append(&log, log_line(sample), cx).await;
            }
            if view.update(cx, |view, cx| show(view, reading, cx)).is_err() {
                return;
            }
            previous = current;
            previous_time = now;
        }
    })
}

/// Returns the refresh rate of the screen that shows `window`, in whole hertz.
pub fn hertz(window: &Window, cx: &App) -> Option<u32> {
    window
        .refresh_interval(cx)
        .map(|interval| (1. / interval.as_secs_f64()).round() as u32)
}

/// Adds one line to the end of the log, on a background thread.
async fn append(log: &Path, line: String, cx: &mut AsyncWindowContext) {
    let log = log.to_path_buf();
    let written = cx
        .background_spawn(async move {
            if let Some(folder) = log.parent() {
                // `?` returns the error to the caller at once, as a `throw` would.
                fs::create_dir_all(folder)?;
            }
            let mut file = OpenOptions::new().create(true).append(true).open(&log)?;
            writeln!(file, "{line}")
        })
        .await;
    if let Err(error) = written {
        eprintln!("mind: the frame log was not written: {error}");
    }
}

/// Returns the first lines of a recording: the time, the Mac, and the names of the columns.
fn header_line() -> String {
    let model = system_value("sysctl", &["-n", "hw.model"]);
    let chip = system_value("sysctl", &["-n", "machdep.cpu.brand_string"]);
    let macos = system_value("sw_vers", &["-productVersion"]);
    format!(
        "# Mind frame meter. Started at {}. Mac: {model} ({chip}), macOS {macos}.\n\
         # time frames under_8.3ms p50_ms p95_ms p99_ms max_ms late display",
        unix_seconds()
    )
}

/// Returns the first line that a system command prints, or "unknown".
fn system_value(program: &str, arguments: &[&str]) -> String {
    // Each call gives `None` on an error, and the last call turns `None` into "unknown".
    Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .and_then(|text| text.lines().next().map(str::to_owned))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Returns the frame times between two snapshots, or `None` when the window drew no frames.
fn sample(
    previous: &FrameDurationSnapshot,
    current: &FrameDurationSnapshot,
    hertz: Option<u32>,
) -> Option<Sample> {
    // The snapshots count from the start of the window. The difference gives this second only.
    let mut draws = current.draw_duration_histogram.clone();
    draws.subtract(&previous.draw_duration_histogram).ok()?;
    let frames = draws.len();
    if frames == 0 {
        return None;
    }
    let milliseconds = |nanos: u64| nanos as f64 / 1_000_000.;
    let late_frames = |snapshot: &FrameDurationSnapshot| -> u64 {
        snapshot
            .by_refresh_interval
            .iter()
            .map(|frames| frames.frames_late)
            .sum()
    };
    let display = hertz.map_or_else(|| "unknown Hz".to_owned(), |hertz| format!("{hertz} Hz"));
    Some(Sample {
        frames,
        under_budget_percent: draws.count_between(0, BUDGET_NANOS) as f64 / frames as f64 * 100.,
        p50_ms: milliseconds(draws.value_at_quantile(0.5)),
        p95_ms: milliseconds(draws.value_at_quantile(0.95)),
        p99_ms: milliseconds(draws.value_at_quantile(0.99)),
        max_ms: milliseconds(draws.max()),
        late: late_frames(current).saturating_sub(late_frames(previous)),
        display,
    })
}

/// Returns one log line for a sample, in the order of the header columns.
fn log_line(sample: &Sample) -> String {
    format!(
        "{} {} {:.1}% {:.2} {:.2} {:.2} {:.2} {} {}",
        unix_seconds(),
        sample.frames,
        sample.under_budget_percent,
        sample.p50_ms,
        sample.p95_ms,
        sample.p99_ms,
        sample.max_ms,
        sample.late,
        sample.display.replace(' ', ""),
    )
}

/// Returns the seconds since 1970, the time format of the log.
fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}
