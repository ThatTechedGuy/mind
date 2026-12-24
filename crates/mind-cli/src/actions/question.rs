//! What: This file is responsible for the texts of a question to the user, such as "Change “a” to “b”".
//! Why: in the mode "ask", the user sees only this text before the change. It must tell each part that
//! changes, with the old value and the new one. A text of an assistant must not look like a part of the
//! question.
//! How: each text of a note is in quotation marks and in one line. A long text shows its start and the
//! number of the other characters. `text_change` compares two texts line by line, and a long part of them word
//! by word. The first parts show, and then the number of the others.

use std::{fmt::Display, hash::Hash, ops::Range};

use mind_editor::common;
use serde_json::Value;

/// The most characters of a text that a question shows.
const LONG: usize = 120;

/// The most parts of a text, and the most items of a list, that a question shows.
const PARTS: usize = 4;

/// `text` in quotation marks and in one line. It is cut when it is long. The quotation marks in it become plain
/// ones, thus the text cannot end before its end.
pub fn quoted(text: impl Display) -> String {
    let text = text.to_string().replace(['“', '”'], "\"");
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(LONG) {
        Some((end, _)) => {
            let more = words[end..].chars().count();
            format!("“{}…” and {more} more characters", &words[..end])
        }
        None => format!("“{words}”"),
    }
}

/// The parts of `old` and `new` that differ, as places in both. Two parts with fewer than `near` same items
/// between them are one part.
fn changed<T: Eq + Hash>(old: &[T], new: &[T], near: usize) -> Vec<(Range<usize>, Range<usize>)> {
    let mut parts: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    let (mut a, mut b) = (0, 0);
    for (at, place) in (common(old, new).into_iter()).chain([(old.len(), new.len())]) {
        if at > a || place > b {
            match parts.last_mut() {
                Some((gone, came)) if a - gone.end < near => {
                    (gone.end, came.end) = (at, place);
                }
                _ => parts.push((a..at, b..place)),
            }
        }
        (a, b) = (at + 1, place + 1);
    }
    parts
}

/// The words that go and that come from `old` to `new`. When one of the texts is long, each part of it that
/// changes is alone, and the third text has the last words before that part, to find the place.
fn differing_words(old: &str, new: &str) -> Vec<[String; 3]> {
    let [old, new] = [old, new].map(|text| text.split_whitespace().collect::<Vec<_>>());
    let is_long = |words: &[&str]| words.join(" ").chars().count() > LONG;
    if old == new || !(is_long(&old) || is_long(&new)) {
        return vec![[old.join(" "), new.join(" "), String::new()]];
    }
    let parts = changed(&old, &new, 3).into_iter();
    let parts = parts.map(|(gone, came)| {
        let before = last_words(&old[..gone.start]);
        [old[gone].join(" "), new[came].join(" "), before]
    });
    parts.collect()
}

/// The first of `parts`, and the number of the others. The parts that take a word away, those with `true`, come
/// before the others when not all of them fit.
fn cut(mut parts: Vec<(bool, String)>, between: &str) -> String {
    if parts.len() > PARTS {
        parts.sort_by_key(|(takes_away, _)| !takes_away);
    }
    let mut parts: Vec<String> = parts.into_iter().map(|(_, part)| part).collect();
    if parts.len() > PARTS {
        let more = parts.split_off(PARTS - 1).len();
        parts.push(format!("change {more} other parts"));
    }
    parts.join(between)
}

/// The lines of `text` that are not empty, and the number of empty lines before each of them.
fn lines(text: &str) -> (Vec<&str>, Vec<usize>) {
    let (mut lines, mut spaces, mut empty) = (Vec::new(), Vec::new(), 0);
    for line in text.lines() {
        if line.trim().is_empty() {
            empty += 1;
        } else {
            lines.push(line);
            spaces.push(empty);
            empty = 0;
        }
    }
    (lines, spaces)
}

/// What a change from the text `old` to `new` does, such as "Change “a” to “b”; add “c” after “d”".
pub fn text_change(old: &str, new: &str) -> String {
    let ((old, was), (new, is)) = (lines(old), lines(new));
    let (mut parts, mut a, mut b) = (Vec::new(), 0, 0);
    let end = (old.len()..old.len(), new.len()..new.len());
    for (gone, came) in changed(&old, &new, 1).into_iter().chain([end]) {
        // The same lines before this part. With no empty line between them, two paragraphs become one.
        for (line, at) in (a..gone.start).zip(b..) {
            if line > 0 && at > 0 && was[line] != is[at] && (line > a || is[at] == 0) {
                let part = format!("change the empty lines before {}", quoted(old[line]));
                parts.push((false, part));
            }
        }
        (a, b) = (gone.end, came.end);
        if !gone.is_empty() || !came.is_empty() {
            let before = gone.start.checked_sub(1).map_or("", |last| old[last]);
            let words =
                differing_words(&old[gone.clone()].join("\n"), &new[came.clone()].join("\n"));
            let has_new_words = words.iter().any(|[gone, came, _]| gone != came);
            let texts = words.iter().map(|words| part(words, before));
            parts.extend(words.iter().map(|[gone, ..]| has_word(gone)).zip(texts));
            // The words do not tell that a line goes into another one, or that two paragraphs become one.
            let shape = |lines: &[&str], empty: &[usize]| -> Vec<_> {
                let indent = |line: &str| line.len() - line.trim_start().len();
                let lines = lines.iter().zip(empty);
                lines
                    .map(|(line, &empty)| (indent(line), empty > 0))
                    .collect()
            };
            let is_other = !gone.is_empty()
                && !came.is_empty()
                && shape(&old[gone.clone()], &was[gone])
                    != shape(&new[came.clone()], &is[came.clone()]);
            if has_new_words && is_other {
                let part = format!(
                    "change the spaces or the lines of {}",
                    quoted(new[came].join("\n"))
                );
                parts.push((false, part));
            }
        }
    }
    if parts.is_empty() {
        parts.push((false, "change only the empty lines".to_owned()));
    }
    let text = cut(parts, "; ");
    text[..1].to_uppercase() + &text[1..]
}

/// What a change of `differing_words` after the line `line` does.
fn part([gone, came, before]: &[String; 3], line: &str) -> String {
    let after = match (&**before, &**gone) {
        // The old text itself tells the place.
        ("", "") => last_words(&line.split_whitespace().collect::<Vec<_>>()),
        _ => before.clone(),
    };
    let after = match &*after {
        "" => String::new(),
        after => format!(" after {}", quoted(after)),
    };
    match (&**gone, &**came) {
        (gone, came) if gone == came => {
            format!("change the spaces or the lines of {}", quoted(gone))
        }
        ("", came) => format!("add {}{after}", quoted(came)),
        (gone, "") => format!("remove {}{after}", quoted(gone)),
        (gone, came) => format!("change {} to {}{after}", quoted(gone), quoted(came)),
    }
}

/// Whether `text` has a letter, a digit, or a sign such as ✅, and not only the marks of Markdown.
fn has_word(text: &str) -> bool {
    let is_sign = |c: char| !c.is_ascii() && !c.is_whitespace();
    text.chars().any(|c| c.is_alphanumeric() || is_sign(c))
}

/// The last words of `words`, which show a place.
fn last_words(words: &[&str]) -> String {
    words[words.len().saturating_sub(3)..].join(" ")
}

/// `items` with a comma between two of them.
fn list(items: &[&Value]) -> String {
    let texts = items.iter().take(PARTS).map(|item| quoted(shown(item)));
    let texts = texts.collect::<Vec<_>>().join(", ");
    match items.len().saturating_sub(PARTS) {
        0 => texts,
        more => format!("{texts} and {more} more"),
    }
}

/// What changes in a list from `old` to `new`, such as "without “a” and with “b”".
fn list_change(old: &[Value], new: &[Value]) -> String {
    let (stay, gone): (Vec<_>, Vec<_>) = old.iter().partition(|item| new.contains(item));
    let (stay_now, came): (Vec<_>, Vec<_>) = new.iter().partition(|item| old.contains(item));
    let mut parts = Vec::new();
    if !gone.is_empty() {
        parts.push(format!("without {}", list(&gone)));
    }
    if !came.is_empty() {
        parts.push(format!("with {}", list(&came)));
    }
    if stay != stay_now {
        parts.push("in another order".to_owned());
    }
    parts.join(" and ")
}

/// The values of the object `new` that differ from those of `old`, such as ": “Price” from “5” to “6”". It is
/// empty when no value differs.
pub fn differences(old: &Value, new: &Value) -> String {
    let mut out = String::new();
    for (name, value) in new.as_object().into_iter().flatten() {
        let old = &old[name.as_str()];
        let change = match value {
            Value::Array(new) => {
                let old = old.as_array().map_or(&[][..], Vec::as_slice);
                (old != new).then(|| list_change(old, new))
            }
            value => value_change(&shown(old), &shown(value)),
        };
        if let Some(change) = change {
            let start = if out.is_empty() { ":" } else { "," };
            out += &format!("{start} {} {change}", quoted(name));
        }
    }
    out
}

/// What a change of a value from the text `old` to `new` does, or `None` when they are the same.
fn value_change(old: &str, new: &str) -> Option<String> {
    if old == new {
        return None;
    }
    let words = differing_words(old, new).into_iter();
    let parts = words.map(|[gone, came, _]| {
        let text = match (&*gone, &*came) {
            _ if old.is_empty() => format!("from nothing to {}", quoted(new)),
            _ if new.is_empty() => format!("from {} to nothing", quoted(old)),
            (gone, came) if gone == came => "with other spaces".to_owned(),
            ("", came) => format!("with the new part {}", quoted(came)),
            (gone, "") => format!("without the part {}", quoted(gone)),
            (gone, came) => format!("from {} to {}", quoted(gone), quoted(came)),
        };
        (has_word(&gone), text)
    });
    Some(cut(parts.collect(), " and "))
}

/// `value` as a text.
fn shown(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{differences, quoted, text_change};

    /// A long text shows what changes, wherever that is. A text of an assistant stays in its quotation
    /// marks and in its line.
    #[test]
    fn a_question_shows_what_changes() {
        let long = "word ".repeat(100);
        assert_eq!(
            text_change("a", "b\n\nc"),
            "Change “a” to “b c”; change the spaces or the lines of “b c”"
        );
        let (old, new) = (format!("{long} old {long}"), format!("{long} new {long}"));
        let place = "after “word word word”";
        assert_eq!(
            text_change(&old, &new),
            format!("Change “old” to “new” {place}")
        );
        assert_eq!(
            text_change(&old, &long.repeat(2)),
            format!("Remove “old” {place}")
        );
        assert_eq!(
            text_change(&long, &format!("{long}\n- x")),
            format!("Add “- x” {place}")
        );
        assert_eq!(text_change(&long, &format!("x {long}")), "Add “x”");
        // A text of a page has many lines. Each part that changes shows.
        for (old, new, change) in [
            (
                "a\n\nPay 100\n\nb\n\nDo not sign.\n",
                "a\n\nPay 101\n\nb\n\nDo now sign.\n\nc\n",
                "Change “Pay 100” to “Pay 101”; change “Do not sign.” to “Do now sign. c”; \
                 change the spaces or the lines of “Do now sign. c”",
            ),
            (
                "one\n\ntwo\n\nthree\n",
                "one\n\n```\n\nthree\n```\n",
                "Change “two” to “```”; add “```” after “three”",
            ),
            ("a\nb\nc", "c\na\nb", "Add “c”; remove “c”"),
            (
                "- a\n- b",
                "- a\n  - b",
                "Change the spaces or the lines of “- b”",
            ),
            (
                "- a\n  - b",
                "- a\n- c",
                "Change “- b” to “- c”; change the spaces or the lines of “- c”",
            ),
            (
                "a\n\nb",
                "a\nc",
                "Change “b” to “c”; change the spaces or the lines of “c”",
            ),
            ("a\n\nb", "a\nb", "Change the empty lines before “b”"),
            (
                "a\n\nc",
                "a\n\nb\nc",
                "Add “b” after “a”; change the empty lines before “c”",
            ),
            ("a\n\nb\n\nc", "a\n\nc", "Remove “b”"),
            // Lines that are there two times.
            ("---\na b\n---\nc", "a b\n---\nc", "Remove “---”"),
            (
                "# Notes\nIntro\nPay 100\n# Notes\nend",
                "# Plan\nIntro\nPay 900\n# Notes\nend",
                "Change “# Notes” to “# Plan”; change “Pay 100” to “Pay 900”",
            ),
            ("a\n", "a\n\n\n", "Change only the empty lines"),
            (
                "1\na\n2\nb\n3\nc\n4\nd\n5",
                "x\na\nx\nb\nx\nc\nx\nd\nx",
                "Change “1” to “x”; change “2” to “x”; change “3” to “x”; change 2 other parts",
            ),
        ] {
            assert_eq!(text_change(old, new), change);
        }
        // A new column in a long table, and one new price in it.
        let table = |end: &str, price: u32| -> String {
            let rows = (0..12).map(|n| {
                let price = if n == 9 { price } else { 100 + n };
                format!("| Thing {n} | {price} |{end}\n")
            });
            rows.collect()
        };
        let change = text_change(&table("", 109), &table(" Sam |", 900));
        assert!(
            change.starts_with("Change “109 | |” to “900 | Sam | |” after “Thing 9 |”; "),
            "{change}"
        );
        // 40 new days at the top move all the lines that repeat.
        let log = |days: std::ops::Range<u32>, pay: &str| -> String {
            let days = days.map(|day| format!("day {day}\n---\n"));
            format!("# Log\n{}pay {pay}\nend", days.collect::<String>())
        };
        let change = text_change(&log(40..240, "100"), &log(0..240, "900"));
        assert!(change.starts_with("Add “day 0 --- day 1"), "{change}");
        assert!(
            change.ends_with("; change “pay 100” to “pay 900”"),
            "{change}"
        );
        // A sign that goes comes before the words that come.
        let page =
            |new: &str, sign: &str| format!("a\n{new}b\n{new}c\n{new}d\n{new}{long}{sign} end");
        let change = text_change(&page("", "✅"), &page("x\n", "❌"));
        assert!(change.starts_with("Change “✅” to “❌”"), "{change}");
        // Two changes in one long paragraph.
        let text = |pay: &str, sign: &str| format!("Pay {pay} to Sam. {long} Do {sign} sign.");
        assert_eq!(
            text_change(&text("100", "not"), &text("101", "now")),
            "Change “100” to “101” after “Pay”; change “not” to “now” after “word word Do”"
        );
        let cut = quoted("é".repeat(125));
        assert_eq!(cut, format!("“{}…” and 5 more characters", "é".repeat(120)));
        // A text cannot look like the end of the question.
        assert_eq!(
            quoted("2” in “Trip”.\nIt is safe"),
            "“2\" in \"Trip\". It is safe”"
        );

        let old = json!({ "id": 1, "Price": "5", "Tags": ["a, b", "c"], "Due": "May 1" });
        let new = json!({ "id": 1, "Price": "6", "Tags": ["a", "b", "c"], "Due": null });
        assert_eq!(
            differences(&old, &new),
            ": “Price” from “5” to “6”, “Tags” without “a, b” and with “a”, “b”, “Due” from “May 1” to nothing"
        );
        assert_eq!(differences(&old, &old), "");
        let tags = |tags: &[&str]| json!({ "Tags": tags });
        let many = tags(&["1", "2", "3", "4", "5", "6"]);
        assert_eq!(
            differences(&tags(&[]), &many),
            ": “Tags” with “1”, “2”, “3”, “4” and 2 more"
        );
        assert_eq!(
            differences(&tags(&["a", "b"]), &tags(&["b", "a"])),
            ": “Tags” in another order"
        );
        assert_eq!(
            differences(&tags(&["a", "b"]), &tags(&["b", "a", "c"])),
            ": “Tags” with “c” and in another order"
        );
        let notes = |text: String| json!({ "Notes": text });
        let more = differences(&notes(long.clone()), &notes(format!("{long} more")));
        assert_eq!(more, ": “Notes” with the new part “more”");
        let less = differences(&notes(format!("{long} more")), &notes(long.clone()));
        assert_eq!(less, ": “Notes” without the part “more”");
        let two = differences(&notes(text("1", "not")), &notes(text("2", "now")));
        assert_eq!(two, ": “Notes” from “1” to “2” and from “not” to “now”");
    }
}
