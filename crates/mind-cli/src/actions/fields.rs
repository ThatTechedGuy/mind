//! What: This file is responsible for the actions on the fields of a database and on their choices.
//! Why: an assistant builds a database field by field, and changes a type when the values need it.
//! How: `DatabaseContent` has the rules, as for the app. One action can make some changes, such as a new
//! name and new choices, and all of them are one transaction. A change of type tells how many values go.

use std::collections::BTreeSet;

use mind_core::{Change, Choice, Field, FieldId, FieldKind, PageId, Value as CellValue};
use mind_editor::Colour;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::Args,
    databases::{Base, kind, kind_name},
    question::{differences, quoted},
};
use crate::mind::{Failure, Mind, Result, title};

/// The names of the colours of a choice.
pub const COLOURS: &[&str] = &[
    "default", "gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red",
];

/// Adds the choices of the argument `choices` to the field `field`.
fn add_choices(base: &mut Base, field: &Field, args: &Args) -> Result<()> {
    let names = args.texts("choices").unwrap_or_default();
    if !names.is_empty() && !field.kind.has_choices() {
        return Err(Failure::new("a field of this type has no choices"));
    }
    for name in names {
        let read = base.content.read_new(&base.tree, field, name);
        base.push(read.map_err(Failure::new)?.1);
    }
    Ok(())
}

/// The answer of an action on the field `field`.
fn facts(field: &Field) -> Value {
    json!({ "id": Uuid::from(field.id).to_string(), "name": field.name })
}

/// What a question tells of the field `id`.
fn shown(base: &Base, id: FieldId) -> Value {
    let fields = base.content.fields();
    let at = fields.iter().position(|field| field.id == id);
    let Some((field, rest)) = at.and_then(|at| fields[at..].split_first()) else {
        return Value::Null;
    };
    let target = field.kind.target().and_then(|to| {
        let name = title(base.tree.page(to)?);
        let mut pages = base.tree.pages().iter();
        Some(
            match pages.any(|page| page.id() != to && title(page) == name) {
                true => format!("{name} ({})", Uuid::from(to)),
                false => name.to_owned(),
            },
        )
    });
    let choices = base.content.choices(id).into_iter();
    json!({
        "name": field.name,
        "type": kind_name(field.kind),
        "links to": target,
        "choices": choices.map(|choice| &*choice.name).collect::<Vec<_>>(),
        "next field": rest.first().map(|next| &*next.name),
    })
}

/// All that goes with the field `id` or with its type, which the user can change during the question.
fn all_of(base: &Base, id: FieldId) -> String {
    // In the order of the ids, thus a new place of a row is no change.
    let rows: BTreeSet<_> = base.tree.children(Some(base.id)).iter().collect();
    let values = rows.into_iter();
    let values: Vec<_> = values
        .filter_map(|&row| Some((row, base.known.value(row, id)?)))
        .collect();
    let field = base.known.field(id);
    format!("{field:?} {:?} {values:?}", base.known.choices(id))
}

pub fn new(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let name = args.line("name").unwrap_or_default();
    let kind = kind(&base.tree, args.need("kind"), args.page("to")?)?;
    let (id, changes) = base.content.add_field(kind);
    base.push(changes);
    base.push(base.content.rename_field(id, &name));
    let field = base.content.field(id).cloned();
    let field = field.expect("the field is in the content now");
    add_choices(&mut base, &field, args)?;
    let what = format!("Add the field {}", quoted(&field.name));
    let more = differences(&json!({ "name": field.name }), &shown(&base, id));
    base.save(mind, &what, &more, (), Vec::new())?;
    Ok(facts(&field))
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let old = base.field(args.need("field"))?;
    let was = shown(&base, old.id);
    let mut lost = 0;
    if let Some(name) = args.text("kind") {
        let kind = kind(&base.tree, name, args.page("to")?)?;
        if old.kind == FieldKind::Title {
            return Err(Failure::new("the title keeps its type"));
        }
        let edit = base.content.change_kind(&base.tree, old.id, kind);
        base.push(edit.changes);
        lost = edit.lost;
    } else if args.text("to").is_some() {
        return Err(Failure::new("“to” needs “kind”"));
    }
    if let Some(name) = args.line("name") {
        base.push(base.content.rename_field(old.id, &name));
    }
    if let Some(before) = args.text("before") {
        let before = match before {
            "" => None,
            next => Some(base.field(next)?),
        };
        let is_title = |field: &Field| field.kind == FieldKind::Title;
        if is_title(&old) || before.as_ref().is_some_and(is_title) {
            return Err(Failure::new("the title is always the first field"));
        }
        let before = before.map(|field| field.id);
        base.push(base.content.move_field(old.id, before));
    }
    let new = base.content.field(old.id).cloned();
    let new = new.expect("the field is still in the content");
    add_choices(&mut base, &new, args)?;
    let mut more = differences(&was, &shown(&base, old.id));
    if lost > 0 {
        more += &format!(
            ". It removes {lost} value{}",
            if lost == 1 { "" } else { "s" }
        );
    }
    let what = format!("Change the field {}", quoted(&old.name));
    let old_values = args.text("kind").map(|_| all_of(&base, old.id));
    base.save(mind, &what, &more, old_values, Vec::new())?;
    let mut answer = facts(&new);
    answer["lost_values"] = lost.into();
    Ok(answer)
}

pub fn remove(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let field = base.field(args.need("field"))?;
    let changes = base.content.remove_field(field.id);
    if changes.is_empty() {
        return Err(Failure::new(
            "a database must have its title, thus this field stays",
        ));
    }
    base.push(changes);
    let what = format!("Remove the field {}", quoted(&field.name));
    let lost = all_of(&base, field.id);
    base.save(mind, &what, "", lost, Vec::new())?;
    Ok(facts(&field))
}

/// Saves `changes` of the choice of the arguments, which `edit` makes.
fn change_choice(
    mind: &Mind,
    args: &Args,
    verb: &str,
    edit: impl Fn(&Base, &Choice) -> Vec<Change>,
) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let field = base.field(args.need("field"))?;
    let choice = base.choice(&field, args.need("choice"))?;
    base.push(edit(&base, &choice));
    let facts = |choice: &Choice| json!({ "name": choice.name, "colour": choice.colour.name() });
    let new = base.content.choice(choice.id).map(facts);
    // A choice that goes also goes out of the rows that have it.
    let lost = new.is_none().then(|| {
        let rows = base.tree.children(Some(base.id)).iter();
        let has = |row: &&PageId| match base.known.value(**row, field.id) {
            Some(CellValue::Choices(ids)) => ids.contains(&choice.id),
            _ => false,
        };
        rows.filter(has).copied().collect::<BTreeSet<PageId>>()
    });
    let more = new.map(|new| differences(&facts(&choice), &new));
    let (choice, field) = (quoted(&choice.name), quoted(&field.name));
    let what = format!("{verb} the choice {choice} of the field {field}");
    base.save(mind, &what, &more.unwrap_or_default(), lost, Vec::new())?;
    Ok(json!({ "field": args.need("field"), "choice": args.need("choice") }))
}

pub fn edit_choice(mind: &Mind, args: &Args) -> Result<Value> {
    let colour = args.text("colour");
    let colour = Colour::ALL
        .into_iter()
        .find(|known| Some(known.name()) == colour);
    let name = args.line("name").unwrap_or_default();
    change_choice(mind, args, "Change", |base, choice| {
        let colour = colour.unwrap_or(choice.colour);
        base.content.edit_choice(choice.id, &name, colour)
    })
}

pub fn remove_choice(mind: &Mind, args: &Args) -> Result<Value> {
    change_choice(mind, args, "Remove", |base, choice| {
        base.content.remove_choice(choice.id)
    })
}
