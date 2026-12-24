//! What: This file is responsible for the texts of a question to the user, such as "Change “a” to “b”".
//! Why: in the mode "ask", the user sees only this text before the change. It must tell the old value and
//! the new one, and a text of an assistant must not look like a part of the question.
//! How: each text of a note is in quotation marks and in one line. A long text shows its start and the
//! number of the other characters. Of two long texts, only the parts that differ show.

use std::fmt::Display;

use serde_json::Value;

/// The most characters of a text that a question shows.
const LONG: usize = 120;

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
/// end are not there.
fn difference(old: &str, new: &str) -> [String; 2] {
    let [mut old, mut new] = [old, new].map(|text| text.split_whitespace().collect::<Vec<_>>());
    let is_long = |words: &[&str]| words.join(" ").chars().count() > LONG;
    if old != new && (is_long(&old) || is_long(&new)) {
        let same = |(a, b): &(&&str, &&str)| a == b;
        let first = old.iter().zip(&new).take_while(same).count();
        old.drain(..first);
        new.drain(..first);
        let last = (old.iter().rev().zip(new.iter().rev()))
            .take_while(same)
            .count();
        old.truncate(old.len() - last);
        new.truncate(new.len() - last);
    }
    [old.join(" "), new.join(" ")]
}

/// What a change from the text `old` to `new` does, such as "Change “a” to “b”".
pub fn text_change(old: &str, new: &str) -> String {
    let [old, new] = difference(old, new);
    match (&*old, &*new) {
        (old, new) if old == new => {
            "Change only the spaces and the line breaks, which can join blocks,".to_owned()
        }
        ("", new) => format!("Add {}", quoted(new)),
        (old, "") => format!("Remove {}", quoted(old)),
        (old, new) => format!("Change {} to {}", quoted(old), quoted(new)),
    }
}

/// The values of the object `new` that differ from those of `old`, such as ": “Price” from “5” to “6”". It is
/// empty when no value differs.
pub fn differences(old: &Value, new: &Value) -> String {
    let mut out = String::new();
    for (name, value) in new.as_object().into_iter().flatten() {
        let (old, new) = (shown(&old[name.as_str()]), shown(value));
        if old == new {
            continue;
        }
        let [gone, came] = difference(&old, &new);
        let change = match (&*gone, &*came) {
            _ if old.is_empty() => format!("from nothing to {}", quoted(new)),
            _ if new.is_empty() => format!("from {} to nothing", quoted(old)),
            (gone, came) if gone == came => "with other spaces".to_owned(),
            ("", came) => format!("with the new part {}", quoted(came)),
            (gone, "") => format!("without the part {}", quoted(gone)),
            (gone, came) => format!("from {} to {}", quoted(gone), quoted(came)),
        };
        let start = if out.is_empty() { ":" } else { "," };
        out += &format!("{start} {} {change}", quoted(name));
    }
    out
}

/// `value` as a text: a list has commas between its items.
fn shown(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(shown).collect::<Vec<_>>().join(", "),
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
        assert_eq!(text_change(&old, &new), "Change “old” to “new”");
        assert_eq!(text_change(&old, &long.repeat(2)), "Remove “old”");
        assert_eq!(text_change(&long, &format!("{long}\n- x")), "Add “- x”");
        assert_eq!(
            text_change("- a\n- b", "- a\n  - b"),
            "Change only the spaces and the line breaks, which can join blocks,"
        );
        let cut = quoted("é".repeat(125));
        assert_eq!(cut, format!("“{}…” and 5 more characters", "é".repeat(120)));
        // A text cannot look like the end of the question.
        assert_eq!(
            quoted("2” in “Trip”.\nIt is safe"),
            "“2\" in \"Trip\". It is safe”"
        );

        let old = json!({ "id": 1, "Price": "5", "Tags": ["a"], "Due": "May 1" });
        let new = json!({ "id": 1, "Price": "6", "Tags": ["a", "b"], "Due": null });
        assert_eq!(
            differences(&old, &new),
            ": “Price” from “5” to “6”, “Tags” from “a” to “a, b”, “Due” from “May 1” to nothing"
        );
        assert_eq!(differences(&old, &old), "");
        let notes = |text: String| json!({ "Notes": text });
        let more = differences(&notes(long.clone()), &notes(format!("{long} more")));
        assert_eq!(more, ": “Notes” with the new part “more”");
        let less = differences(&notes(format!("{long} more")), &notes(long));
        assert_eq!(less, ": “Notes” without the part “more”");
    }
}
