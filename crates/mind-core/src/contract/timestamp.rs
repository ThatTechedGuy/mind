//! The time of an event, as a plain value.

use std::time::{SystemTime, UNIX_EPOCH};

/// A time in milliseconds after 1970-01-01 00:00 UTC.
///
/// A core function gets the time as an argument. Thus a test can give a fixed time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Timestamp(i64);

impl Timestamp {
    /// Makes a timestamp from milliseconds after 1970-01-01 00:00 UTC.
    pub const fn from_unix_milliseconds(milliseconds: i64) -> Self {
        Self(milliseconds)
    }

    /// Returns the milliseconds after 1970-01-01 00:00 UTC.
    pub const fn as_unix_milliseconds(self) -> i64 {
        self.0
    }
}

impl From<SystemTime> for Timestamp {
    /// A time that an `i64` cannot hold becomes the nearest time that it can hold.
    fn from(time: SystemTime) -> Self {
        let milliseconds = match time.duration_since(UNIX_EPOCH) {
            Ok(after_1970) => i64::try_from(after_1970.as_millis()).unwrap_or(i64::MAX),
            Err(before_1970) => i64::try_from(before_1970.duration().as_millis())
                .map_or(i64::MIN, |milliseconds| -milliseconds),
        };
        Self(milliseconds)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn system_time_becomes_milliseconds_after_1970() {
        let after = UNIX_EPOCH + Duration::from_millis(1_796_515_200_123);
        assert_eq!(
            Timestamp::from(after).as_unix_milliseconds(),
            1_796_515_200_123
        );
    }

    #[test]
    fn system_time_before_1970_is_negative() {
        let before = UNIX_EPOCH - Duration::from_millis(1_500);
        assert_eq!(Timestamp::from(before).as_unix_milliseconds(), -1_500);
    }

    #[test]
    fn timestamps_sort_by_time() {
        let earlier = Timestamp::from_unix_milliseconds(10);
        let later = Timestamp::from_unix_milliseconds(11);
        assert!(earlier < later);
    }
}
