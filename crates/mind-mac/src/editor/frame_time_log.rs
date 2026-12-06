//! The frame-time log: the frame durations and the key-to-frame durations of the editor,
//! against the pass rule of tech plan section 5.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

/// The pass rule: 95% of frames take less than this duration.
pub const FRAME_DURATION_LIMIT: Duration = Duration::from_micros(8_300);

/// The pass rule: a key event gives a submitted frame in less than this duration.
pub const KEY_TO_FRAME_DURATION_LIMIT: Duration = Duration::from_millis(8);

/// The pass rule: this percent of the frames must be below [`FRAME_DURATION_LIMIT`].
pub const FRAME_PERCENT_BELOW_LIMIT: usize = 95;

/// The log keeps this number of the newest samples of each kind.
///
/// At 120 frames in each second, the samples are the last 13 minutes.
pub const SAMPLE_CAPACITY: usize = 100_000;

/// The newest durations of one kind, up to a constant number.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NewestDurations {
    durations: VecDeque<Duration>,
    capacity: usize,
}

impl NewestDurations {
    /// Makes an empty list. It gets all its memory now, thus a later sample allocates nothing.
    fn with_capacity(capacity: usize) -> Self {
        Self {
            durations: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Adds a duration. When the list is full, the oldest duration goes out.
    fn record_duration(&mut self, duration: Duration) {
        if self.durations.len() == self.capacity {
            self.durations.pop_front();
        }
        self.durations.push_back(duration);
    }

    /// Returns the statistics of the durations against a limit.
    fn summarize(&self, limit: Duration) -> FrameTimeSummary {
        let mut sorted_durations: Vec<Duration> = self.durations.iter().copied().collect();
        sorted_durations.sort_unstable();
        let sample_count_below_limit = sorted_durations.partition_point(|sample| *sample < limit);
        FrameTimeSummary {
            sample_count: sorted_durations.len(),
            sample_count_below_limit,
            limit,
            median: find_percentile(&sorted_durations, 50),
            percentile_95: find_percentile(&sorted_durations, 95),
            maximum: sorted_durations.last().copied(),
        }
    }
}

/// Returns the smallest sample that is not less than `percent` percent of the samples.
///
/// This is the nearest-rank method. It returns a sample of the list, not a mean of two samples.
/// Returns `None` for an empty list.
fn find_percentile(sorted_durations: &[Duration], percent: usize) -> Option<Duration> {
    let rank = (sorted_durations.len() * percent).div_ceil(100);
    sorted_durations.get(rank.checked_sub(1)?).copied()
}

/// The log of the frame durations and of the key-to-frame durations.
///
/// The log reads no clock. The caller measures each duration and gives it to the log.
/// The log keeps the newest [`SAMPLE_CAPACITY`] samples of each kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameTimeLog {
    frame_durations: NewestDurations,
    key_to_frame_durations: NewestDurations,
}

impl FrameTimeLog {
    /// Makes an empty log. It gets all its memory now, thus a later sample allocates nothing.
    pub fn new() -> Self {
        Self {
            frame_durations: NewestDurations::with_capacity(SAMPLE_CAPACITY),
            key_to_frame_durations: NewestDurations::with_capacity(SAMPLE_CAPACITY),
        }
    }

    /// Adds the duration of one frame: from the start of its work to its submission.
    pub fn record_frame_duration(&mut self, duration: Duration) {
        self.frame_durations.record_duration(duration);
    }

    /// Adds the duration from one key event to the submission of the frame that shows it.
    pub fn record_key_to_frame_duration(&mut self, duration: Duration) {
        self.key_to_frame_durations.record_duration(duration);
    }

    /// Returns the statistics of the samples that the log has now.
    ///
    /// The function sorts a copy of the samples. Do not call it for each frame.
    pub fn summarize(&self) -> FrameTimeReport {
        FrameTimeReport {
            frames: self.frame_durations.summarize(FRAME_DURATION_LIMIT),
            key_to_frame: self
                .key_to_frame_durations
                .summarize(KEY_TO_FRAME_DURATION_LIMIT),
        }
    }
}

impl Default for FrameTimeLog {
    fn default() -> Self {
        Self::new()
    }
}

/// The statistics of the samples of one kind, against the limit of that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameTimeSummary {
    sample_count: usize,
    sample_count_below_limit: usize,
    limit: Duration,
    median: Option<Duration>,
    percentile_95: Option<Duration>,
    maximum: Option<Duration>,
}

impl FrameTimeSummary {
    /// Returns the number of samples.
    pub const fn sample_count(&self) -> usize {
        self.sample_count
    }

    /// Returns the number of samples that are less than the limit.
    pub const fn sample_count_below_limit(&self) -> usize {
        self.sample_count_below_limit
    }

    /// Returns the limit of the pass rule for this kind of sample.
    pub const fn limit(&self) -> Duration {
        self.limit
    }

    /// Returns the sample in the middle, or the lower of the two middle samples.
    ///
    /// Returns `None` when there is no sample.
    pub const fn median(&self) -> Option<Duration> {
        self.median
    }

    /// Returns the smallest sample that is not less than 95% of the samples.
    ///
    /// Returns `None` when there is no sample.
    pub const fn percentile_95(&self) -> Option<Duration> {
        self.percentile_95
    }

    /// Returns the largest sample, or `None` when there is no sample.
    pub const fn maximum(&self) -> Option<Duration> {
        self.maximum
    }

    /// Returns the share of the samples that are less than the limit, from 0.0 to 1.0.
    ///
    /// Returns `None` when there is no sample.
    pub fn share_below_limit(&self) -> Option<f64> {
        if self.sample_count == 0 {
            return None;
        }
        Some(self.sample_count_below_limit as f64 / self.sample_count as f64)
    }

    /// Returns `true` if `percent` percent or more of the samples are less than the limit.
    ///
    /// Returns `true` when there is no sample, because no sample is at or above the limit.
    fn has_percent_below_limit(&self, percent: usize) -> bool {
        self.sample_count_below_limit * 100 >= self.sample_count * percent
    }

    /// Writes the statistics in milliseconds, or `no samples`.
    fn write_statistics(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Some(median), Some(percentile_95), Some(maximum), Some(share_below_limit)) = (
            self.median,
            self.percentile_95,
            self.maximum,
            self.share_below_limit(),
        ) else {
            return write!(formatter, "no samples");
        };
        write!(
            formatter,
            "{} samples, median {:.2} ms, 95th percentile {:.2} ms, maximum {:.2} ms, \
             {:.2}% below {:.2} ms",
            self.sample_count,
            convert_to_milliseconds(median),
            convert_to_milliseconds(percentile_95),
            convert_to_milliseconds(maximum),
            share_below_limit * 100.0,
            convert_to_milliseconds(self.limit),
        )
    }
}

/// Returns a duration as a number of milliseconds with a fraction.
fn convert_to_milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

/// The statistics of a [`FrameTimeLog`] for the two kinds of sample.
///
/// The `Display` form is two lines for the log file, one for each kind, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameTimeReport {
    frames: FrameTimeSummary,
    key_to_frame: FrameTimeSummary,
}

impl FrameTimeReport {
    /// Returns the statistics of the frame durations, against [`FRAME_DURATION_LIMIT`].
    pub const fn frames(&self) -> FrameTimeSummary {
        self.frames
    }

    /// Returns the statistics of the key-to-frame durations, against
    /// [`KEY_TO_FRAME_DURATION_LIMIT`].
    pub const fn key_to_frame(&self) -> FrameTimeSummary {
        self.key_to_frame
    }

    /// Returns `true` if [`FRAME_PERCENT_BELOW_LIMIT`] percent or more of the frames are below
    /// [`FRAME_DURATION_LIMIT`].
    ///
    /// Returns `false` when there is no frame sample, because then there is no evidence.
    pub fn frames_obey_pass_rule(&self) -> bool {
        self.frames.sample_count > 0
            && self
                .frames
                .has_percent_below_limit(FRAME_PERCENT_BELOW_LIMIT)
    }

    /// Returns `true` if each key-to-frame duration is below [`KEY_TO_FRAME_DURATION_LIMIT`].
    ///
    /// Returns `true` when there is no key sample. A log of only scroll frames has none.
    pub fn key_to_frame_obeys_pass_rule(&self) -> bool {
        self.key_to_frame.has_percent_below_limit(100)
    }

    /// Returns `true` if the samples obey the two parts of the pass rule of tech plan section 5.
    ///
    /// Returns `false` for an empty log. See the two functions that give the parts.
    pub fn obeys_pass_rule(&self) -> bool {
        self.frames_obey_pass_rule() && self.key_to_frame_obeys_pass_rule()
    }
}

/// Returns the word that a log line ends with.
fn name_pass_or_fail(obeys_pass_rule: bool) -> &'static str {
    if obeys_pass_rule { "pass" } else { "fail" }
}

impl fmt::Display for FrameTimeReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "frames: ")?;
        self.frames.write_statistics(formatter)?;
        let frames_result = name_pass_or_fail(self.frames_obey_pass_rule());
        write!(formatter, ", {frames_result}\nkey to frame: ")?;
        self.key_to_frame.write_statistics(formatter)?;
        let key_to_frame_result = name_pass_or_fail(self.key_to_frame_obeys_pass_rule());
        write!(formatter, ", {key_to_frame_result}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    fn microseconds(count: u64) -> Duration {
        Duration::from_micros(count)
    }

    #[test]
    fn limits_are_the_values_of_the_tech_plan() {
        assert_eq!(FRAME_DURATION_LIMIT.as_nanos(), 8_300_000);
        assert_eq!(KEY_TO_FRAME_DURATION_LIMIT.as_nanos(), 8_000_000);
        assert_eq!(FRAME_PERCENT_BELOW_LIMIT, 95);
    }

    #[test]
    fn summary_of_the_samples_1_to_100_has_known_values() {
        let mut log = FrameTimeLog::new();
        // The order of the samples must not change the statistics.
        for count in (1..=100).rev() {
            log.record_frame_duration(milliseconds(count));
        }
        let frames = log.summarize().frames();
        assert_eq!(frames.sample_count(), 100);
        assert_eq!(frames.median(), Some(milliseconds(50)));
        assert_eq!(frames.percentile_95(), Some(milliseconds(95)));
        assert_eq!(frames.maximum(), Some(milliseconds(100)));
        // The samples 1 ms to 8 ms are below 8.3 ms.
        assert_eq!(frames.sample_count_below_limit(), 8);
        assert_eq!(frames.share_below_limit(), Some(0.08));
        assert_eq!(frames.limit(), FRAME_DURATION_LIMIT);
    }

    #[test]
    fn percentile_uses_the_nearest_rank() {
        let sorted: Vec<Duration> = [10, 20, 30, 40].into_iter().map(milliseconds).collect();
        // 50% of 4 samples is the rank 2. 95% of 4 samples is the rank 3.8, thus the rank 4.
        assert_eq!(find_percentile(&sorted, 50), Some(milliseconds(20)));
        assert_eq!(find_percentile(&sorted, 95), Some(milliseconds(40)));
        assert_eq!(find_percentile(&sorted[..1], 50), Some(milliseconds(10)));
        assert_eq!(find_percentile(&sorted[..1], 95), Some(milliseconds(10)));
        // 95% of 20 samples is the rank 19. 95% of 21 samples is the rank 19.95, thus 20.
        let twenty: Vec<Duration> = (1..=20).map(milliseconds).collect();
        assert_eq!(find_percentile(&twenty, 95), Some(milliseconds(19)));
        let twenty_one: Vec<Duration> = (1..=21).map(milliseconds).collect();
        assert_eq!(find_percentile(&twenty_one, 95), Some(milliseconds(20)));
        assert_eq!(find_percentile(&[], 95), None);
    }

    #[test]
    fn empty_log_has_no_statistics_and_does_not_obey_the_pass_rule() {
        let report = FrameTimeLog::new().summarize();
        for summary in [report.frames(), report.key_to_frame()] {
            assert_eq!(summary.sample_count(), 0);
            assert_eq!(summary.median(), None);
            assert_eq!(summary.percentile_95(), None);
            assert_eq!(summary.maximum(), None);
            assert_eq!(summary.share_below_limit(), None);
        }
        assert!(!report.frames_obey_pass_rule());
        assert!(report.key_to_frame_obeys_pass_rule());
        assert!(!report.obeys_pass_rule());
        assert_eq!(
            report.to_string(),
            "frames: no samples, fail\nkey to frame: no samples, pass"
        );
        assert_eq!(FrameTimeLog::default(), FrameTimeLog::new());
    }

    #[test]
    fn frame_at_the_limit_is_not_below_the_limit() {
        let mut log = FrameTimeLog::new();
        log.record_frame_duration(microseconds(8_299));
        assert!(log.summarize().frames_obey_pass_rule());

        let mut log = FrameTimeLog::new();
        log.record_frame_duration(microseconds(8_300));
        assert_eq!(log.summarize().frames().sample_count_below_limit(), 0);
        assert!(!log.summarize().frames_obey_pass_rule());
    }

    #[test]
    fn frames_pass_with_95_percent_below_the_limit_and_fail_with_less() {
        // 19 of 20 frames are fast: 95%.
        let mut log = FrameTimeLog::new();
        for _ in 0..19 {
            log.record_frame_duration(milliseconds(4));
        }
        log.record_frame_duration(milliseconds(30));
        let report = log.summarize();
        assert_eq!(report.frames().share_below_limit(), Some(0.95));
        assert!(report.frames_obey_pass_rule());
        assert!(report.obeys_pass_rule());

        // 18 of 20 frames are fast: 90%.
        let mut log = FrameTimeLog::new();
        for _ in 0..18 {
            log.record_frame_duration(milliseconds(4));
        }
        log.record_frame_duration(milliseconds(30));
        log.record_frame_duration(milliseconds(30));
        let report = log.summarize();
        assert_eq!(report.frames().share_below_limit(), Some(0.9));
        assert!(!report.frames_obey_pass_rule());
        assert!(!report.obeys_pass_rule());

        // 94 of 99 frames are fast: 94.9%.
        let mut log = FrameTimeLog::new();
        for _ in 0..94 {
            log.record_frame_duration(milliseconds(4));
        }
        for _ in 0..5 {
            log.record_frame_duration(milliseconds(9));
        }
        assert!(!log.summarize().frames_obey_pass_rule());
    }

    #[test]
    fn one_slow_key_breaks_the_pass_rule() {
        let mut log = FrameTimeLog::new();
        log.record_frame_duration(milliseconds(4));
        for _ in 0..999 {
            log.record_key_to_frame_duration(microseconds(7_999));
        }
        let report = log.summarize();
        assert!(report.key_to_frame_obeys_pass_rule());
        assert!(report.obeys_pass_rule());

        // A key at the limit is not below the limit.
        log.record_key_to_frame_duration(milliseconds(8));
        let report = log.summarize();
        assert_eq!(report.key_to_frame().sample_count(), 1_000);
        assert_eq!(report.key_to_frame().sample_count_below_limit(), 999);
        assert_eq!(report.key_to_frame().limit(), KEY_TO_FRAME_DURATION_LIMIT);
        assert!(!report.key_to_frame_obeys_pass_rule());
        assert!(report.frames_obey_pass_rule());
        assert!(!report.obeys_pass_rule());
    }

    #[test]
    fn the_two_kinds_of_sample_stay_apart() {
        let mut log = FrameTimeLog::new();
        log.record_frame_duration(milliseconds(2));
        log.record_key_to_frame_duration(milliseconds(5));
        log.record_key_to_frame_duration(milliseconds(7));
        let report = log.summarize();
        assert_eq!(report.frames().sample_count(), 1);
        assert_eq!(report.frames().maximum(), Some(milliseconds(2)));
        assert_eq!(report.key_to_frame().sample_count(), 2);
        assert_eq!(report.key_to_frame().median(), Some(milliseconds(5)));
        assert_eq!(report.key_to_frame().maximum(), Some(milliseconds(7)));
    }

    #[test]
    fn report_writes_one_line_for_each_kind_in_milliseconds() {
        let mut log = FrameTimeLog::new();
        for duration in [1_234, 2_000, 2_500, 12_340] {
            log.record_frame_duration(microseconds(duration));
        }
        log.record_key_to_frame_duration(microseconds(7_250));
        log.record_key_to_frame_duration(microseconds(7_750));
        // Frames: the median is the rank 2, the 95th percentile is the rank 4, and 3 of 4
        // samples are below the limit.
        assert_eq!(
            log.summarize().to_string(),
            "frames: 4 samples, median 2.00 ms, 95th percentile 12.34 ms, maximum 12.34 ms, \
             75.00% below 8.30 ms, fail\n\
             key to frame: 2 samples, median 7.25 ms, 95th percentile 7.75 ms, maximum 7.75 ms, \
             100.00% below 8.00 ms, pass"
        );
    }

    #[test]
    fn full_list_drops_its_oldest_duration_and_keeps_its_memory() {
        let mut newest_durations = NewestDurations::with_capacity(3);
        let capacity_before = newest_durations.durations.capacity();
        for count in 1..=5 {
            newest_durations.record_duration(milliseconds(count));
        }
        assert_eq!(
            newest_durations.durations,
            [milliseconds(3), milliseconds(4), milliseconds(5)]
        );
        assert_eq!(newest_durations.durations.capacity(), capacity_before);
    }

    #[test]
    fn log_keeps_only_the_newest_samples_up_to_its_capacity() {
        let mut log = FrameTimeLog::new();
        // The first sample is slow. It goes out when the log is full.
        log.record_frame_duration(milliseconds(500));
        for _ in 0..SAMPLE_CAPACITY {
            log.record_frame_duration(milliseconds(1));
        }
        let frames = log.summarize().frames();
        assert_eq!(frames.sample_count(), SAMPLE_CAPACITY);
        assert_eq!(frames.maximum(), Some(milliseconds(1)));
    }
}
