//! What: This file is responsible for the rule that makes the old versions of a page fewer.
//! Why: a page that changes each day for years must not fill the disk. The user looks for the text
//! of an hour ago, or for the text of some month, but not for the text of one minute of last year.
//! How: the time has parts of a day, of a week, and of four weeks, from a fixed start. The last
//! version of each part stays. A longer part is made of whole shorter parts, thus a version that
//! stays for its week also stayed for its day, and it does not matter how often the rule runs.

/// One day, in milliseconds.
const DAY: i64 = 24 * 60 * 60 * 1000;

/// The indexes of the versions to remove at `now`. `times` has the time of each version, the newest
/// first, in milliseconds since 1970. Each version of the last day stays. Before that, one version
/// stays for each day of 30 days, then for each week of a year, and then for each four weeks.
pub(super) fn too_many(times: &[i64], now: i64) -> Vec<usize> {
    let part = |time: i64| {
        let length = match now - time {
            // Also a time in the future, from a clock that was wrong.
            ..DAY => return None,
            age if age < 30 * DAY => DAY,
            age if age < 365 * DAY => 7 * DAY,
            _ => 28 * DAY,
        };
        Some((length, time.div_euclid(length)))
    };
    let mut last = None;
    let mut remove = Vec::new();
    for (index, &time) in times.iter().enumerate() {
        let part = part(time);
        if part.is_some() && part == last {
            remove.push(index);
        }
        last = part;
    }
    remove
}

#[cfg(test)]
mod tests {
    use super::{DAY, too_many};

    /// Three years of work, with 0 to 5 versions on each day at random times. The rule runs after each
    /// version, as in the app. The history stays small, each version of the last day is there, and the
    /// last version of each of the 29 days before it.
    #[test]
    fn three_years_of_changes_stay_small_and_keep_the_last_of_each_day() {
        let mut seed = 7_u64;
        let mut below = |n: i64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as i64 % n
        };
        let start = 20_000 * DAY;
        let (mut all, mut kept) = (Vec::new(), Vec::new());
        for day in 0..3 * 365 {
            let mut times: Vec<i64> = (0..below(6)).map(|_| below(DAY)).collect();
            times.sort();
            for time in times {
                let now = start + day * DAY + time;
                all.insert(0, now);
                kept.insert(0, now);
                for index in too_many(&kept, now).into_iter().rev() {
                    kept.remove(index);
                }
                let recent = |time: &&i64| now - **time < DAY;
                assert!(
                    all.iter()
                        .take_while(recent)
                        .eq(kept.iter().take_while(recent))
                );
                for past in 1..30 {
                    let day = now.div_euclid(DAY) - past;
                    let last = all.iter().find(|time| time.div_euclid(DAY) == day);
                    let young = |time: &&i64| now - **time < 30 * DAY;
                    if let Some(last) = last.filter(young) {
                        assert!(kept.contains(last), "day {day} lost its last version");
                    }
                }
            }
        }
        // 5 of the last day, 30 days, 49 weeks, and 27 parts of four weeks, and the ends of the ranges.
        assert!((80..=115).contains(&kept.len()), "{}", kept.len());
    }
}
