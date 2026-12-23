//! What: This file is responsible for the calendar rules of the lists. It gives the ranges of the
//! Date filter. It also gives the group of a page, by the day that the user last worked with it.
//! Why: the Mac app and the iPhone app must put each page in the same group. A day is not
//! always 24 hours: the day of a change of daylight saving time has 23 or 25.
//! How: each rule counts calendar days back from the start of today, in the time zone of the
//! device, with `jiff`. The apps only give the labels.

use std::time::SystemTime;

use jiff::{Timestamp, ToSpan as _, tz::TimeZone};

use crate::{DateField, DateRange};

/// A choice of the Date filter: the pages changed since the start of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateChoice {
    /// Since the start of today.
    Today,
    /// Today and the 6 days before it.
    LastWeek,
    /// Today and the 29 days before it.
    LastMonth,
}

impl DateChoice {
    /// The choices, in the order of the menus.
    pub const ALL: [DateChoice; 3] = [Self::Today, Self::LastWeek, Self::LastMonth];

    /// The range of the pages that changed since the first day of this choice, at `now`.
    pub fn range(self, now: SystemTime) -> DateRange {
        self.range_in(now, &TimeZone::system())
    }

    fn range_in(self, now: SystemTime, zone: &TimeZone) -> DateRange {
        let days = match self {
            Self::Today => 0,
            Self::LastWeek => 6,
            Self::LastMonth => 29,
        };
        DateRange {
            field: DateField::Edited,
            from: start_of_day(now, days, zone),
            to: None,
        }
    }
}

/// The group of a page in the list of recent pages, by the day that the user last opened or
/// changed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recency {
    /// Today.
    Today,
    /// Yesterday.
    Yesterday,
    /// One of the 6 days before yesterday.
    PastWeek,
    /// One of the 23 days before those.
    PastMonth,
    /// Earlier.
    Older,
}

impl Recency {
    /// The group of a page that the user last worked with at `time`, when it is `now`.
    pub fn of(time: SystemTime, now: SystemTime) -> Self {
        Self::of_in(time, now, &TimeZone::system())
    }

    /// The name of the group in a list.
    pub fn name(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Yesterday => "Yesterday",
            Self::PastWeek => "Past week",
            Self::PastMonth => "Past 30 days",
            Self::Older => "Older",
        }
    }

    fn of_in(time: SystemTime, now: SystemTime, zone: &TimeZone) -> Self {
        let since = |days| time >= start_of_day(now, days, zone);
        if since(0) {
            Self::Today
        } else if since(1) {
            Self::Yesterday
        } else if since(7) {
            Self::PastWeek
        } else if since(30) {
            Self::PastMonth
        } else {
            Self::Older
        }
    }
}

/// The start of the calendar day `days` days before the day of `now`, in `zone`. A time that
/// `jiff` cannot use, such as one before the year -9999, gives `now`.
fn start_of_day(now: SystemTime, days: i64, zone: &TimeZone) -> SystemTime {
    Timestamp::try_from(now)
        .ok()
        .and_then(|now| {
            let day = now
                .to_zoned_datetime(zone.clone())
                .checked_sub(days.days())
                .ok()?;
            day.start_of_day().ok()
        })
        .and_then(|start| SystemTime::try_from(start.timestamp()).ok())
        .unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use jiff::{Timestamp, tz::TimeZone};

    use super::{DateChoice, Recency};

    /// New York: the clocks went forward at 02:00 on Sunday 9 March 2025, thus that day had
    /// 23 hours.
    fn new_york() -> TimeZone {
        TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
    }

    fn at(utc: &str) -> SystemTime {
        SystemTime::try_from(utc.parse::<Timestamp>().unwrap()).unwrap()
    }

    #[test]
    fn a_short_day_still_counts_as_one_day() {
        // Monday 10 March, 09:00 in New York. Saturday 8 March, 23:30 in New York is two
        // days ago, but it is less than 48 hours before the start of today.
        let now = at("2025-03-10T13:00:00Z");
        let saturday_night = at("2025-03-09T04:30:00Z");
        let zone = new_york();
        assert_eq!(
            Recency::of_in(saturday_night, now, &zone),
            Recency::PastWeek
        );
        // Sunday 9 March, 00:30 in New York is yesterday.
        assert_eq!(
            Recency::of_in(at("2025-03-09T05:30:00Z"), now, &zone),
            Recency::Yesterday
        );
        // Monday 00:00 in New York is 04:00 UTC: today starts there.
        assert_eq!(
            Recency::of_in(at("2025-03-10T04:00:00Z"), now, &zone),
            Recency::Today
        );
        assert_eq!(
            Recency::of_in(at("2025-03-10T03:59:59Z"), now, &zone),
            Recency::Yesterday
        );
    }

    #[test]
    fn the_last_week_starts_at_midnight_six_days_ago() {
        // Monday 10 March, 09:00 in New York. Six days before is Tuesday 4 March, which
        // starts at 05:00 UTC, before the change of the clocks.
        let range = DateChoice::LastWeek.range_in(at("2025-03-10T13:00:00Z"), &new_york());
        assert_eq!(range.from, at("2025-03-04T05:00:00Z"));
        assert_eq!(range.to, None);
    }
}
