//! What: This file is responsible for the texts of a question to the user, such as "Change “a” to “b”".
//! Why: in the mode "ask", the user sees only this text before the change. It must tell each part that
//! changes, with the old value and the new one. A text of an assistant must not look like a part of the
//! question.
//! How: each text of a note is in quotation marks and in one line. A long text shows its start and the
//! number of the other characters. `text_change` compares two texts line by line: it goes on from the next
//! line that both have. The first parts show, and then the number of the others.

use std::{collections::HashMap, fmt::Display};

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

/// The words of `old` and `new`. When one of them is long, the words that both have at the start and at the
/// end are not there. The third text then has the last words of that start, to find the place.
fn difference(old: &str, new: &str) -> [String; 3] {
    let [mut old, mut new] = [old, new].map(|text| text.split_whitespace().collect::<Vec<_>>());
    let mut before = String::new();
    let is_long = |words: &[&str]| words.join(" ").chars().count() > LONG;
    if old != new && (is_long(&old) || is_long(&new)) {
        let same = |(a, b): &(&&str, &&str)| a == b;
        let first = old.iter().zip(&new).take_while(same).count();
        before = last_words(&old[..first]);
        old.drain(..first);
        new.drain(..first);
        let last = (old.iter().rev().zip(new.iter().rev()))
            .take_while(same)
            .count();
        old.truncate(old.len() - last);
        new.truncate(new.len() - last);
    }
    [old.join(" "), new.join(" "), before]
}

/// The lines of `text` that are not empty, each with the number of empty lines before it.
fn lines(text: &str) -> Vec<(usize, &str)> {
    let (mut lines, mut empty) = (Vec::new(), 0);
    for line in text.lines() {
        if line.trim().is_empty() {
            empty += 1;
        } else {
            lines.push((empty, line));
            empty = 0;
        }
    }
    lines
}

/// What a change from the text `old` to `new` does, such as "Change “a” to “b”; add “c” after “d”".
pub fn text_change(old: &str, new: &str) -> String {
    let (old, new) = (lines(old), lines(new));
    let mut places: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, (_, line)) in new.iter().enumerate() {
        places.entry(line).or_default().push(at);
    }
    let (mut parts, mut joined) = (Vec::new(), true);
    let (mut a, mut b) = (0, 0);
    while a < old.len() || b < new.len() {
        if let (Some((was, line)), Some((is, same))) = (old.get(a), new.get(b))
            && line == same
        {
            // With no empty line between them, two paragraphs become one.
            if a > 0 && b > 0 && was != is && (joined || *is == 0) {
                parts.push(format!("change the empty lines before {}", quoted(line)));
            }
            (a, b, joined) = (a + 1, b + 1, true);
            continue;
        }
        let next = (a..old.len()).find_map(|at| {
            let places = places.get(old[at].1)?;
            let place = places.get(places.partition_point(|&place| place < b))?;
            Some((at, *place))
        });
        let (next_a, next_b) = next.unwrap_or((old.len(), new.len()));
        let text = |part: &[(usize, &str)]| {
            let lines = part.iter().map(|(_, line)| *line);
            lines.collect::<Vec<_>>().join("\n")
        };
        let before = a.checked_sub(1).map_or("", |last| old[last].1);
        let (gone, came) = (text(&old[a..next_a]), text(&new[b..next_b]));
        parts.push(part(&gone, &came, before));
        (a, b, joined) = (next_a, next_b, false);
    }
    if parts.is_empty() {
        parts.push("change only the empty lines".to_owned());
    }
    if parts.len() > PARTS {
        let more = parts.split_off(PARTS - 1).len();
        parts.push(format!("change {more} other parts"));
    }
    let text = parts.join("; ");
    text[..1].to_uppercase() + &text[1..]
}

/// What a change from the lines `old` to `new` after the line `line` does.
fn part(old: &str, new: &str, line: &str) -> String {
    let [gone, came, before] = difference(old, new);
    let after = match (&*before, &*gone) {
        // The old text itself tells the place.
        ("", "") => last_words(&line.split_whitespace().collect::<Vec<_>>()),
        _ => before,
    };
    let after = match &*after {
        "" => String::new(),
        after => format!(" after {}", quoted(after)),
    };
    match (&*gone, &*came) {
        (gone, came) if gone == came => {
            format!("change the spaces or the lines of {}", quoted(gone))
        }
        ("", came) => format!("add {}{after}", quoted(came)),
        (gone, "") => format!("remove {}{after}", quoted(gone)),
        (gone, came) => format!("change {} to {}{after}", quoted(gone), quoted(came)),
    }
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
    let gone: Vec<_> = old.iter().filter(|item| !new.contains(item)).collect();
    let came: Vec<_> = new.iter().filter(|item| !old.contains(item)).collect();
    match (&gone[..], &came[..]) {
        ([], []) => "in another order".to_owned(),
        ([], came) => format!("with {}", list(came)),
        (gone, []) => format!("without {}", list(gone)),
        (gone, came) => format!("without {} and with {}", list(gone), list(came)),
    }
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
    let [gone, came, _] = difference(old, new);
    Some(match (&*gone, &*came) {
        _ if old == new => return None,
        _ if old.is_empty() => format!("from nothing to {}", quoted(new)),
        _ if new.is_empty() => format!("from {} to nothing", quoted(old)),
        (gone, came) if gone == came => "with other spaces".to_owned(),
        ("", came) => format!("with the new part {}", quoted(came)),
        (gone, "") => format!("without the part {}", quoted(gone)),
        (gone, came) => format!("from {} to {}", quoted(gone), quoted(came)),
    })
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
        assert_eq!(text_change("a", "b\n\nc"), "Change “a” to “b c”");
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
                "Change “Pay 100” to “Pay 101”; change “Do not sign.” to “Do now sign. c”",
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
            ("a\n\nb", "a\nb", "Change the empty lines before “b”"),
            (
                "a\n\nc",
                "a\n\nb\nc",
                "Add “b” after “a”; change the empty lines before “c”",
            ),
            ("a\n\nb\n\nc", "a\n\nc", "Remove “b”"),
            ("a\n", "a\n\n\n", "Change only the empty lines"),
            (
                "1\na\n2\nb\n3\nc\n4\nd\n5",
                "x\na\nx\nb\nx\nc\nx\nd\nx",
                "Change “1” to “x”; change “2” to “x”; change “3” to “x”; change 2 other parts",
            ),
        ] {
            assert_eq!(text_change(old, new), change);
        }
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
        let notes = |text: String| json!({ "Notes": text });
        let more = differences(&notes(long.clone()), &notes(format!("{long} more")));
        assert_eq!(more, ": “Notes” with the new part “more”");
        let less = differences(&notes(format!("{long} more")), &notes(long));
        assert_eq!(less, ": “Notes” without the part “more”");
    }
}
