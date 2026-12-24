//! What: This file is responsible for the text of a value. It writes a value as text, and it reads text
//! as a value of a kind of field.
//! Why: copy and paste use text, and a change of the type of a field keeps each value whose text fits
//! the new type. One pair of rules serves them all, thus a copied value pastes as the same value.
//! How: `value_text` writes a value as the table shows it. `Reader` reads many texts for one field. It
//! finds a choice or a page by its name in a map, and makes a new choice for a new name, thus 10,000
//! texts take one pass. A text that does not fit the kind is a `Misfit`. Two choices or two pages can have
//! one name. A paste then takes the first one. An assistant must give the id, which `exact_text` shows in
//! the place of such a name, thus it never writes another one than it read.

use std::{
    collections::{HashMap, HashSet},
    mem,
};

use jiff::civil::Date;
use mind_editor::{Colour, link};
use uuid::Uuid;

use super::edit::key_at_end;
use crate::{
    PageId, PageTree,
    databases::{Change, Choice, ChoiceId, DatabaseContent, Field, FieldId, FieldKind, Value},
};

/// The forms of a day that Mind reads, after "2026-12-23". A form of only numbers, such as
/// "3/4/2026", is not here: it is a different day in each country.
const DATE_FORMS: [&str; 4] = ["%b %d, %Y", "%B %d, %Y", "%d %b %Y", "%d %B %Y"];

/// The day in `text`, such as "2026-12-23" or "Dec 23, 2026", or `None` when it has none.
pub(super) fn read_date(text: &str) -> Option<Date> {
    let text = text.trim();
    text.parse().ok().or_else(|| {
        DATE_FORMS
            .iter()
            .find_map(|form| Date::strptime(form, text).ok())
    })
}

/// The number in `text`, such as "-1.5" or "1,234.5". A comma counts only between groups of three
/// digits, thus "1,5" is not 15.
fn read_number(text: &str) -> Option<f64> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let plain = match text.split_once(',') {
        None => text.to_owned(),
        Some((first, rest)) => {
            let (groups, _) = rest.split_once('.').unwrap_or((rest, ""));
            let first = first.trim_start_matches(['-', '+']);
            let grouped = digits(first)
                && first.len() <= 3
                && groups
                    .split(',')
                    .all(|part| digits(part) && part.len() == 3);
            grouped.then(|| text.replace(',', ""))?
        }
    };
    // "inf" and "nan" are words for a person, not numbers.
    plain.parse().ok().filter(|number: &f64| number.is_finite())
}

/// A text that is not a value of the kind of the field.
#[derive(Debug, PartialEq)]
pub(super) struct Misfit;

impl DatabaseContent {
    /// The text of the cell of `field` on the row `row`, for the clipboard. An empty cell gives an
    /// empty text.
    pub fn text(&self, tree: &PageTree, row: PageId, field: &Field) -> String {
        match field.kind {
            FieldKind::Title => tree.page(row).map_or("", |page| page.title()).to_owned(),
            FieldKind::Text
            | FieldKind::Number
            | FieldKind::Choice
            | FieldKind::Choices
            | FieldKind::Date
            | FieldKind::Checkbox
            | FieldKind::Link
            | FieldKind::Relation(_) => self
                .value(row, field.id)
                .map(|value| self.value_text(tree, value))
                .unwrap_or_default(),
        }
    }

    /// The text of `value` as the views show it. A choice or a page that is gone has no text.
    pub fn value_text(&self, tree: &PageTree, value: &Value) -> String {
        value_words(
            value,
            |id| self.choice(id).map(|choice| choice.name.as_str()),
            |id| tree.page(id).map(|page| page.title()),
        )
    }

    /// The value that the user typed as `text` in a cell or a filter of `field`, `Ok(None)` for an
    /// empty text, or `Err` when it does not fit the kind, such as letters in a number.
    pub fn read(
        &self,
        tree: &PageTree,
        field: &Field,
        text: &str,
    ) -> Result<Option<Value>, String> {
        Ok(self.read_new(tree, field, text)?.0)
    }

    /// As `read`, but also returns the changes that make the new choices of the value. They must come
    /// before the value. A name that two choices or two pages have does not fit.
    pub fn read_new(
        &self,
        tree: &PageTree,
        field: &Field,
        text: &str,
    ) -> Result<(Option<Value>, Vec<Change>), String> {
        let mut reader = Reader::new(self, tree, field.id, field.kind);
        if let Some(name) = reader.shared_name(text) {
            return Err(format!("more than one has the name “{name}”. Give the id"));
        }
        let value = reader
            .read(text)
            .map_err(|Misfit| format!("“{text}” is not a {}", field.kind.name().to_lowercase()))?;
        Ok((value, reader.made().collect()))
    }

    /// The texts of `values` of the field `field`, as `value_text` gives them. When the names do not give the
    /// same choices or pages again, the text has their ids, which `read_new` also reads.
    pub fn exact_texts<'a>(
        &self,
        tree: &PageTree,
        field: &Field,
        values: impl IntoIterator<Item = Option<&'a Value>>,
    ) -> Vec<String> {
        let mut reader = Reader::new(self, tree, field.id, field.kind);
        let mut exact = |value: &Value| {
            // The value with no choice and no page that is gone, and its ids. A page can also go to another
            // place, and then it is no row of the other database.
            let (value, ids): (Value, Vec<Uuid>) = match value {
                Value::Choices(ids) => {
                    let known = ids.iter().filter(|id| self.choices.contains_key(id));
                    let known: Vec<ChoiceId> = known.copied().collect();
                    let ids = known.iter().map(|id| id.0).collect();
                    (Value::Choices(known), ids)
                }
                Value::Pages(ids) => {
                    let known = ids.iter().filter(|id| reader.ids.contains(&id.0));
                    let known: Vec<PageId> = known.copied().collect();
                    let ids = known.iter().map(|id| id.0).collect();
                    (Value::Pages(known), ids)
                }
                _ => return self.value_text(tree, value),
            };
            let text = self.value_text(tree, &value);
            match reader.shared_name(&text).is_none() && reader.read(&text) == Ok(Some(value)) {
                true => text,
                false => {
                    let ids = ids.iter().map(Uuid::to_string);
                    ids.collect::<Vec<_>>().join(", ")
                }
            }
        };
        let values = values.into_iter();
        values
            .map(|value| value.map(&mut exact).unwrap_or_default())
            .collect()
    }
}

/// The text of `value` as the views show it. `choice` gives the name of a choice, and `page` the title of a
/// page. A choice or a page that is gone has no text.
pub(crate) fn value_words<'a>(
    value: &Value,
    choice: impl Fn(ChoiceId) -> Option<&'a str>,
    page: impl Fn(PageId) -> Option<&'a str>,
) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Choices(choices) => join(choices.iter().filter_map(|id| choice(*id))),
        Value::Date(date) => date.strftime("%b %-d, %Y").to_string(),
        Value::Checked => "Yes".to_owned(),
        Value::Pages(pages) => join(pages.iter().filter_map(|id| page(*id))),
    }
}

/// The parts with a comma between them.
fn join<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

/// A name as `Reader` compares it: capital and small letters are the same.
fn folded(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The names in `text`, which has a comma between two of them. A name can also have commas in it, at most
/// `longest`: then the longest name that `known` has wins.
fn names<'a, T>(text: &'a str, known: &HashMap<String, T>, longest: usize) -> Vec<&'a str> {
    let mut names = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let commas = rest.match_indices(',').map(|(at, _)| at);
        let ends: Vec<usize> = commas.chain([rest.len()]).take(longest + 1).collect();
        let is_name = |end: &&usize| known.contains_key(&folded(&rest[..**end]));
        let end = *ends.iter().rev().find(is_name).unwrap_or(&ends[0]);
        names.push(rest[..end].trim());
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    names.retain(|name| !name.is_empty());
    names
}

/// Reads texts as values of one field.
pub(super) struct Reader {
    field: FieldId,
    kind: FieldKind,
    /// The choices of the field by their names, with the new ones.
    choices: HashMap<String, ChoiceId>,
    /// The number of choices before the new ones.
    count: usize,
    /// The new choices.
    made: Vec<Choice>,
    /// The order key of the last choice.
    last_key: String,
    /// The rows of the other database by their titles.
    pages: HashMap<String, PageId>,
    /// The names that two of them have.
    shared: HashSet<String>,
    /// The ids of all the choices, and of all the rows of the other database.
    ids: HashSet<Uuid>,
    /// The most commas that a name of a choice or a page has.
    longest: usize,
}

impl Reader {
    /// Makes the reader of texts for the field `field`, as if it had the kind `kind`.
    pub(super) fn new(
        content: &DatabaseContent,
        tree: &PageTree,
        field: FieldId,
        kind: FieldKind,
    ) -> Self {
        let (mut choices, mut shared, mut ids) = (HashMap::new(), HashSet::new(), HashSet::new());
        let (mut last_key, mut count) = (String::new(), 0);
        if kind.has_choices() {
            for choice in content.choices(field) {
                ids.insert(choice.id.0);
                last_key.clone_from(&choice.order_key);
                count += 1;
                // The first of two choices with one name wins.
                if *choices.entry(folded(&choice.name)).or_insert(choice.id) != choice.id {
                    shared.insert(folded(&choice.name));
                }
            }
        }
        let mut pages = HashMap::new();
        let rows = kind.target().map_or(&[][..], |id| tree.children(Some(id)));
        for &id in rows {
            ids.insert(id.0);
            if let Some(page) = tree.page(id).filter(|page| !page.title().is_empty())
                && *pages.entry(folded(page.title())).or_insert(id) != id
            {
                shared.insert(folded(page.title()));
            }
        }
        let commas = |name: &String| name.matches(',').count();
        let longest = choices.keys().chain(pages.keys()).map(commas).max();
        Self {
            field,
            kind,
            longest: longest.unwrap_or(0),
            choices,
            count,
            made: Vec::new(),
            last_key,
            pages,
            shared,
            ids,
        }
    }

    /// The first name in `text` that two choices or two pages have.
    fn shared_name<'a>(&self, text: &'a str) -> Option<&'a str> {
        let is_shared = |name: &&str| self.shared.contains(&folded(name));
        match self.kind {
            FieldKind::Choice => Some(text.trim()).filter(is_shared),
            FieldKind::Choices => names(text, &self.choices, self.longest)
                .into_iter()
                .find(is_shared),
            FieldKind::Relation(_) => names(text, &self.pages, self.longest)
                .into_iter()
                .find(is_shared),
            _ => None,
        }
    }

    /// The choice or the page with the id `text`.
    fn by_id(&self, text: &str) -> Option<Uuid> {
        let id = link::page_of(text).or_else(|| Uuid::try_parse(text).ok());
        id.filter(|id| self.ids.contains(id))
    }

    /// The value in `text`, or `None` when it is empty.
    pub(super) fn read(&mut self, text: &str) -> Result<Option<Value>, Misfit> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }
        Ok(Some(match self.kind {
            FieldKind::Title | FieldKind::Text => Value::Text(text.to_owned()),
            FieldKind::Link => Value::Text(trimmed.to_owned()),
            FieldKind::Number => Value::Number(read_number(trimmed).ok_or(Misfit)?),
            FieldKind::Date => Value::Date(read_date(trimmed).ok_or(Misfit)?),
            FieldKind::Checkbox => match folded(trimmed).as_str() {
                "yes" | "true" | "1" | "x" | "✓" => Value::Checked,
                "no" | "false" | "0" => return Ok(None),
                _ => return Err(Misfit),
            },
            FieldKind::Choice => Value::Choices(vec![self.choice(trimmed)]),
            FieldKind::Choices => {
                let mut choices = Vec::new();
                for name in names(trimmed, &self.choices, self.longest) {
                    let id = self.choice(name);
                    if !choices.contains(&id) {
                        choices.push(id);
                    }
                }
                return Ok(Value::Choices(choices).not_empty());
            }
            FieldKind::Relation(_) => {
                let mut pages = Vec::new();
                for name in names(trimmed, &self.pages, self.longest) {
                    let page = self.pages.get(&folded(name)).copied();
                    let id = page
                        .or_else(|| self.by_id(name).map(PageId))
                        .ok_or(Misfit)?;
                    if !pages.contains(&id) {
                        pages.push(id);
                    }
                }
                return Ok(Value::Pages(pages).not_empty());
            }
        }))
    }

    /// The choice with the name or the id `name`. A new name makes a choice.
    fn choice(&mut self, name: &str) -> ChoiceId {
        if let Some(id) = self.by_id(name) {
            return ChoiceId(id);
        }
        *self.choices.entry(folded(name)).or_insert_with(|| {
            let count = self.count + self.made.len();
            let choice = new_choice(self.field, name, &mut self.last_key, count);
            let id = choice.id;
            self.made.push(choice);
            id
        })
    }

    /// The changes that make the new choices.
    pub(super) fn made(&mut self) -> impl Iterator<Item = Change> + use<> {
        mem::take(&mut self.made)
            .into_iter()
            .map(|choice| Change::Choice(choice.id, Some(choice)))
    }
}

/// A new choice after the last key `last_key`, which becomes its key. `count` is the number of choices
/// before it: each new choice takes the next colour.
pub(super) fn new_choice(
    field: FieldId,
    name: &str,
    last_key: &mut String,
    count: usize,
) -> Choice {
    *last_key = key_at_end(last_key);
    // The first colour is "default", which is no colour.
    let colours = &Colour::ALL[1..];
    Choice {
        id: ChoiceId::new(),
        field,
        name: name.to_owned(),
        colour: colours[count % colours.len()],
        order_key: last_key.clone(),
    }
}

#[cfg(test)]
mod tests {
    use crate::databases::{FieldKind, Value, fixtures::Sample};

    /// 60 random databases where two choices have one name, and the rows of a link often have one title. The
    /// exact text of each value reads as the same value. A name that two have does not read at all.
    #[test]
    fn an_exact_text_reads_as_the_same_value() {
        let mut ids = 0;
        for seed in 0..60 {
            let mut sample = Sample::new(20, seed);
            for field in sample.content.fields().to_vec() {
                if let [first, .., last] = sample.content.choices(field.id)[..] {
                    let (id, name) = (last.id, first.name.to_uppercase());
                    let changes = sample.content.edit_choice(id, &name, last.colour);
                    sample.content.apply(changes);
                }
            }
            sample.fill();
            let (content, tree) = (&sample.content, &sample.tree);
            for field in &content.fields()[1..] {
                let rows = sample.rows();
                let values = rows.iter().map(|&row| content.value(row, field.id));
                let texts = content.exact_texts(tree, field, values);
                for (row, text) in rows.into_iter().zip(texts) {
                    let value = content.value(row, field.id);
                    let (read, new) = content.read_new(tree, field, &text).unwrap();
                    assert_eq!((read.as_ref(), new.len()), (value, 0), "{text}");
                    let shown = content.text(tree, row, field);
                    if shown != text {
                        ids += 1;
                        assert!(matches!(value, Some(Value::Choices(_) | Value::Pages(_))));
                    }
                }
                if field.kind.has_choices() {
                    let name = &content.choices(field.id)[0].name;
                    assert!(content.read_new(tree, field, name).is_err());
                }
                if let FieldKind::Relation(other) = field.kind {
                    let page = tree.children(Some(other))[0];
                    let address = mind_editor::link::page_address(page.into());
                    let (read, _) = content.read_new(tree, field, &address).unwrap();
                    assert_eq!(read, Some(Value::Pages(vec![page])));
                }
            }
        }
        assert!(ids > 100);
    }
}
