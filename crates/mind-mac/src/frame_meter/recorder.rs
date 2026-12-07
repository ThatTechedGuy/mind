//! What: reads the frame times of a window once a second, and writes them to a log file.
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

use gpui_kit::{AppContext as _, AsyncWindowContext, Context, FrameDurationSnapshot, Task, Window};

use super::FrameMeter;

/// The time between two readings.
const INTERVAL: Duration = Duration::from_secs(1);

/// The time of one frame on a 120 Hz screen, in nanoseconds.
const BUDGET_NANOS: u64 = 8_333_333;

/// The frame times of one second.
#[derive(Debug, Clone)]
pub struct Sample {
    /// The number of frames that the window drew.
    pub frames: u64,
    /// The share of frames that took less than 8.3 ms, from 0 to 100.
    pub under_budget_percent: f64,
    /// Half of the frames took less time than this.
    pub p50_ms: f64,
    /// 95% of the frames took less time than this.
    pub p95_ms: f64,
    /// 99% of the frames took less time than this.
    pub p99_ms: f64,
    /// The slowest frame.
    pub max_ms: f64,
    /// Frames that missed the refresh of the screen.
    pub late: u64,
    /// The refresh rate of the screen, such as "120 Hz", or "unknown Hz".
    pub display: String,
}

/// Starts to record the frames of `window`. It stops when the task is dropped or the
/// window closes.
pub(super) fn record(log: PathBuf, window: &Window, cx: &mut Context<FrameMeter>) -> Task<()> {
    // An `async` block can wait (`.await`) without blocking the UI thread.
    cx.spawn_in(window, async move |meter, cx| {
        // `sysctl` and the disk are slow, thus they run on a background thread.
        let header = cx.background_spawn(async { header_line() }).await;
        append(&log, header, cx).await;

        // `let Ok(x) = ... else { return }` stops the recorder when the window is closed.
        let Ok(mut previous) = cx.update(|window, _| window.frame_duration_snapshot()) else {
            return;
        };
        loop {
            cx.background_executor().timer(INTERVAL).await;
            let Ok(current) = cx.update(|window, _| window.frame_duration_snapshot()) else {
                return;
            };
            // Skip a second with one frame or none. When the window is idle, that one frame
            // is the meter's own update, and to show it would draw one more frame each second.
            if let Some(sample) = sample(&previous, &current).filter(|sample| sample.frames > 1) {
                append(&log, log_line(&sample), cx).await;
                if meter
                    .update(cx, |meter, cx| meter.show(sample, cx))
                    .is_err()
                {
                    return;
                }
            }
            previous = current;
        }
    })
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
fn sample(previous: &FrameDurationSnapshot, current: &FrameDurationSnapshot) -> Option<Sample> {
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
    let display = current
        .by_refresh_interval
        .iter()
        .rev()
        .find_map(|frames| frames.refresh_interval)
        .map_or_else(
            || "unknown Hz".to_owned(),
            |interval| format!("{:.0} Hz", 1. / interval.as_secs_f64()),
        );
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
