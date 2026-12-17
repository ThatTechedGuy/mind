//! What: This file is responsible for the text of the times of a page. The lists and the bar of a
//! note show "just now", "5m ago", or "Dec 3". The menu of a note shows "Dec 5, 2026, 7:43 PM".
//! Why: each view of each app must show a time in the same words. One place holds the rule,
//! thus the Mac app and the iPhone app cannot drift apart.
//! How: plain functions of a `SystemTime`, in the time zone of the device, with `jiff`. A
//! time that `jiff` cannot use gives an empty text, thus a view shows nothing, not a wrong date.

use std::time::SystemTime;

use jiff::{Timestamp, tz::TimeZone};

/// The time that "just now" lasts.
const JUST_NOW_SECONDS: u64 = 60;

/// Whether `time_ago` gives "just now" for `then`. A view uses it to skip a redraw that would
/// not change the text.
pub fn is_just_now(then: SystemTime, now: SystemTime) -> bool {
    now.duration_since(then)
        .map_or(true, |since| since.as_secs() < JUST_NOW_SECONDS)
}

/// Returns how long ago `then` was, in the short form of Notion: "just now", "5m ago",
/// "3h ago". After a day, it returns the date: "Dec 3", or "Dec 3, 2025" in an earlier year.
pub fn time_ago(then: SystemTime, now: SystemTime) -> String {
    // A time in the future, from a device with a wrong clock, counts as now.
    let seconds = now.duration_since(then).map_or(0, |since| since.as_secs());
    match seconds {
        0..JUST_NOW_SECONDS => "just now".to_owned(),
        60..3_600 => format!("{}m ago", seconds / 60),
        3_600..86_400 => format!("{}h ago", seconds / 3_600),
        _ => {
            let (Ok(then), Ok(now)) = (Timestamp::try_from(then), Timestamp::try_from(now)) else {
                return String::new();
            };
            let zone = TimeZone::system();
            let then = then.to_zoned_datetime(zone.clone());
            let format = if then.year() == now.to_zoned_datetime(zone).year() {
                "%b %-d"
            } else {
                "%b %-d, %Y"
            };
            then.strftime(format).to_string()
        }
    }
}

/// The full date and time of `time`: "Dec 5, 2026, 7:43 PM".
pub fn date_time(time: SystemTime) -> String {
    Timestamp::try_from(time).map_or(String::new(), |time| {
        time.to_zoned_datetime(TimeZone::system())
            .strftime("%b %-d, %Y, %-I:%M %p")
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::{is_just_now, time_ago};

    #[test]
    fn just_now_ends_after_a_minute_and_matches_time_ago() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        for (seconds_ago, just_now) in [(0, true), (59, true), (60, false)] {
            let then = now - Duration::from_secs(seconds_ago);
            assert_eq!(is_just_now(then, now), just_now);
            assert_eq!(time_ago(then, now) == "just now", just_now);
        }
        // A time in the future, from a wrong clock, counts as now.
        assert!(is_just_now(now + Duration::from_secs(5), now));
    }
}
