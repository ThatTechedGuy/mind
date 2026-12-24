//! What: This file is responsible for the answer of an action as lines to read.
//! Why: a person in Terminal and an assistant read a note best as its Markdown. In JSON, each line break and
//! each quotation mark has an escape, and an assistant makes mistakes when it copies them.
//! How: a value of an object is one line, `name: value`. A list has one line of JSON for each item. The
//! Markdown comes last, after a blank line, exactly as it is.

use serde_json::Value;

/// The name of the value that is Markdown.
pub const MARKDOWN: &str = "markdown";

/// The lines of `answer`. `--json` prints the JSON itself.
pub fn text(answer: &Value) -> String {
    let Some(values) = answer.as_object() else {
        return lines(answer);
    };
    let mut out = String::new();
    for (name, value) in values.iter().filter(|(name, _)| *name != MARKDOWN) {
        let between = if value.is_array() { "\n" } else { " " };
        out += &format!("{name}:{between}{}\n", lines(value));
    }
    if let Some(markdown) = values.get(MARKDOWN).and_then(Value::as_str) {
        out += "\n";
        out += markdown;
    }
    out
}

/// One value: a text as it is, and a list with one line for each item.
fn lines(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) if items.is_empty() => "none".to_owned(),
        Value::Array(items) => items.iter().map(lines).collect::<Vec<_>>().join("\n"),
        value => value.to_string(),
    }
}
