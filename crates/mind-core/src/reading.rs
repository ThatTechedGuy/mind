//! What: This file is responsible for the order of text as a person reads it, such as "Note 2" before
//! "Note 10".
//! Why: the lists of pages sort in SQL, and the views of a database sort in Rust. The two must give
//! the same order.
//! How: one function compares two texts letter by letter. `database` gives it to SQLite as the
//! collation `reading`, and the rules of the databases call it.

use std::cmp::Ordering;

/// Compares two texts as a person reads them: with no difference between capital and small
/// letters, and each run of digits as one number, thus "Note 2" comes before "Note 10".
pub(crate) fn reading(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (x, y) = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => (x, y),
        };
        let order = if x.is_ascii_digit() && y.is_ascii_digit() {
            // The longer number, without its leading zeros, is the larger one. Numbers of the
            // same length compare as text.
            let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                let mut digits = String::new();
                while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                    digits.push(digit);
                }
                digits.trim_start_matches('0').to_owned()
            };
            let (x, y) = (number(&mut a), number(&mut b));
            x.len().cmp(&y.len()).then(x.cmp(&y))
        } else {
            a.next();
            b.next();
            x.to_lowercase().cmp(y.to_lowercase())
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::reading;

    #[test]
    fn reading_order_reads_numbers_as_numbers_and_ignores_case() {
        assert_eq!(reading("Note 2", "Note 10"), Ordering::Less);
        assert_eq!(reading("Note 10", "Note 9b"), Ordering::Greater);
        assert_eq!(reading("beta", "Alpha"), Ordering::Greater);
        assert_eq!(reading("Note 007", "note 7"), Ordering::Equal);
        assert_eq!(reading("Note", "Note 1"), Ordering::Less);
    }
}
