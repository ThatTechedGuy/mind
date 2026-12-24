//! What: This file is responsible for the arguments of an action. It checks what an assistant gave, and
//! gives the action each value in its type.
//! Why: a command of Terminal and a tool of MCP give the same arguments. One check for both gives the same
//! answer to the same mistake, and an action never sees a wrong type.
//! How: both give a JSON object. `Args::new` compares it with the parameters of the action. A misspelled
//! name is an error, because the action would else do something other than the assistant wants.

use std::fmt::Display;

use mind_core::PageId;
use mind_editor::{BlockId, link};
use serde_json::{Map, Value};
use uuid::Uuid;

use super::{Action, Kind, Param};
use crate::mind::{Failure, Result};

/// The checked arguments of one call.
pub struct Args(Map<String, Value>);

impl Args {
    /// Checks `given` for `action`. A `null` is as no value, because some assistants send it for each
    /// argument that they do not use.
    pub fn new(action: &Action, given: Map<String, Value>) -> Result<Self> {
        let mut args = Map::new();
        for (name, value) in given {
            let param = action.params.iter().find(|param| param.name == name);
            let param = param.ok_or_else(|| {
                let names: Vec<&str> = action.params.iter().map(|param| param.name).collect();
                let names = names.join(", ");
                Failure::new(format!(
                    "“{}” has no “{name}”. It takes: {names}",
                    action.name
                ))
            })?;
            if !value.is_null() {
                let value = checked(param, value).ok_or_else(|| {
                    Failure::new(format!("“{name}” must be {}", param.kind.wanted()))
                })?;
                args.insert(name, value);
            }
        }
        match action
            .params
            .iter()
            .find(|param| param.needed && !args.contains_key(param.name))
        {
            Some(param) => Err(Failure::new(format!(
                "“{}” needs “{}”",
                action.name, param.name
            ))),
            None => Ok(Self(args)),
        }
    }

    /// The text `name`, or `None` when the assistant did not give it.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str()
    }

    /// The text `name`, which the table says is there.
    pub fn need(&self, name: &str) -> &str {
        self.text(name).expect("`Args::new` checks it")
    }

    /// The text `name` as one line, such as a title.
    pub fn line(&self, name: &str) -> Option<String> {
        let text = self.text(name)?;
        Some(text.split(['\n', '\r']).collect::<Vec<_>>().join(" "))
    }

    /// The texts of the list `name`, or `None` when the assistant did not give it. An empty text is no
    /// item, thus Terminal can give an empty list.
    pub fn texts(&self, name: &str) -> Option<Vec<&str>> {
        let texts = self.0.get(name)?.as_array()?.iter();
        let texts = texts.filter_map(Value::as_str);
        Some(texts.filter(|text| !text.is_empty()).collect())
    }

    /// The names and the texts of the values `name`.
    pub fn values(&self, name: &str) -> impl Iterator<Item = (&str, &str)> {
        let values = self.0.get(name).and_then(Value::as_object);
        (values.into_iter().flatten()).filter_map(|(name, value)| Some((&**name, value.as_str()?)))
    }

    /// The number `name`, or `usual`.
    pub fn count(&self, name: &str, usual: usize) -> usize {
        let count = self.0.get(name).and_then(Value::as_u64);
        count.map_or(usual, |count| count as usize)
    }

    /// Whether the assistant gave the flag `name`.
    pub fn flag(&self, name: &str) -> bool {
        self.0.get(name) == Some(&Value::Bool(true))
    }

    /// The id `name` of a page, a block, or another thing of Mind.
    pub fn id(&self, name: &str) -> Result<Option<Uuid>> {
        self.text(name).map(id).transpose()
    }

    /// The page `name`.
    pub fn page(&self, name: &str) -> Result<Option<PageId>> {
        Ok(self.id(name)?.map(PageId::from))
    }

    /// The page `name`, which the table says is there.
    pub fn need_page(&self, name: &str) -> Result<PageId> {
        id(self.need(name)).map(PageId::from)
    }

    /// The pages of the list `name`, which the table says is there.
    pub fn pages(&self, name: &str) -> Result<Vec<PageId>> {
        let texts = self.texts(name).unwrap_or_default();
        let pages = texts.into_iter().map(|text| id(text).map(PageId::from));
        pages.collect()
    }

    /// The block `name`.
    pub fn block(&self, name: &str) -> Result<Option<BlockId>> {
        Ok(self.id(name)?.map(BlockId::from_uuid))
    }
}

/// Reads an id, or an address of Mind with an id at its end, such as `mind://page/<id>`.
pub fn id(text: &str) -> Result<Uuid> {
    let text = text.trim();
    let end = text.strip_prefix("mind://file/").unwrap_or(text);
    let id = link::page_of(text).or_else(|| Uuid::try_parse(end).ok());
    id.ok_or_else(|| Failure::new(format!("“{text}” is not an id of Mind")))
}

/// `value` as `param` needs it, or `None` when it does not fit. A number or a yes is correct for a text,
/// because an assistant writes the value of a field so.
fn checked(param: &Param, value: Value) -> Option<Value> {
    let text = |value: Value| match value {
        Value::String(_) => Some(value),
        Value::Number(number) => Some(number.to_string().into()),
        Value::Bool(yes) => Some(yes.to_string().into()),
        _ => None,
    };
    match param.kind {
        Kind::Text | Kind::Markdown => text(value),
        Kind::OneOf(names) => {
            let value = value.as_str()?.to_lowercase();
            names.contains(&&*value).then(|| value.into())
        }
        Kind::Count => match &value {
            Value::String(digits) => digits.parse::<u64>().ok().map(Value::from),
            _ => value.is_u64().then_some(value),
        },
        Kind::Flag => value.is_boolean().then_some(value),
        Kind::Texts => match value {
            Value::Array(texts) => texts.into_iter().map(text).collect(),
            one => text(one).map(|one| Value::Array(vec![one])),
        },
        Kind::Values => match value {
            Value::Object(values) => values
                .into_iter()
                .map(|(name, value)| {
                    // An empty text clears a value.
                    let value = if value.is_null() {
                        "".into()
                    } else {
                        text(value)?
                    };
                    Some((name, value))
                })
                .collect(),
            _ => None,
        },
    }
}

/// `text` in quotation marks, in one line, and cut when it is long. It is for a question to the user.
pub fn quoted(text: impl Display) -> String {
    let words = text.to_string();
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(120) {
        Some((end, _)) => format!("“{}…”", &words[..end]),
        None => format!("“{words}”"),
    }
}
