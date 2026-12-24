//! What: This file is responsible for the form of a value in the database file.
//! Why: one column holds the values of all the kinds of fields. A released form must not change, or an
//! old file opens with wrong values.
//! How: a text and a day are text, and a day has the form "2026-12-23". A number is a real number, and
//! a checked checkbox is the integer 1. Choices and pages are a blob with 16 bytes for each id. The
//! kind of the field tells how to read them. A value that does not fit the kind, such as in a damaged
//! file, reads as no value, thus the other values still show.

use rusqlite::types::{Value as SqlValue, ValueRef};
use uuid::Uuid;

use crate::databases::{FieldKind, Value};

/// The form of `value` in the file.
pub(super) fn to_sql(value: &Value) -> SqlValue {
    let blob =
        |ids: Vec<Uuid>| SqlValue::Blob(ids.into_iter().flat_map(Uuid::into_bytes).collect());
    match value {
        Value::Text(text) => SqlValue::Text(text.clone()),
        Value::Number(number) => SqlValue::Real(*number),
        Value::Choices(choices) => blob(choices.iter().map(|&id| id.into()).collect()),
        Value::Date(date) => SqlValue::Text(date.to_string()),
        Value::Checked => SqlValue::Integer(1),
        Value::Pages(pages) => blob(pages.iter().map(|&id| id.into()).collect()),
    }
}

/// The value of a field of the kind `kind`, or `None` when `value` does not fit the kind.
pub(crate) fn from_sql(kind: FieldKind, value: ValueRef<'_>) -> Option<Value> {
    let value = match kind {
        FieldKind::Title => return None,
        FieldKind::Text | FieldKind::Link => Value::Text(value.as_str().ok()?.to_owned()),
        FieldKind::Number => Value::Number(value.as_f64().ok()?),
        FieldKind::Choice | FieldKind::Choices => Value::Choices(ids(value)?),
        FieldKind::Date => Value::Date(value.as_str().ok()?.parse().ok()?),
        FieldKind::Checkbox => (value.as_i64().ok()? == 1).then_some(Value::Checked)?,
        FieldKind::Relation(_) => Value::Pages(ids(value)?),
    };
    value.not_empty()
}

/// The ids in a blob.
fn ids<T: From<Uuid>>(value: ValueRef<'_>) -> Option<Vec<T>> {
    let (ids, []) = value.as_blob().ok()?.as_chunks::<16>() else {
        return None;
    };
    Some(ids.iter().map(|id| Uuid::from_bytes(*id).into()).collect())
}
