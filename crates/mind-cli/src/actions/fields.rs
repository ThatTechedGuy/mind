//! What: This file is responsible for the actions on the fields of a database and on their choices.
//! Why: an assistant builds a database field by field, and changes a type when the values need it.
//! How: `DatabaseContent` has the rules, as for the app. One action can make some changes, such as a new
//! name and new choices, and all of them are one transaction. A change of type tells how many values go.

use mind_core::{Change, Field};
use mind_editor::Colour;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::{Args, quoted},
    databases::{Base, kind},
};
use crate::mind::{Failure, Mind, Result};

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
    base.save(
        mind,
        &format!("Add the field {}", quoted(&field.name)),
        Vec::new(),
    )?;
    Ok(facts(&field))
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let old = base.field(args.need("field"))?;
    let mut lost = 0;
    if let Some(name) = args.text("kind") {
        let kind = kind(&base.tree, name, args.page("to")?)?;
        if old.kind == mind_core::FieldKind::Title {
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
            next => Some(base.field(next)?.id),
        };
        base.push(base.content.move_field(old.id, before));
    }
    let new = base.content.field(old.id).cloned();
    let new = new.expect("the field is still in the content");
    add_choices(&mut base, &new, args)?;
    let values = match lost {
        0 => String::new(),
        lost => format!(", which removes {lost} values,"),
    };
    let summary = format!("Change the field {}{values}", quoted(&old.name));
    base.save(mind, &summary, Vec::new())?;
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
    let summary = format!("Remove the field {}", quoted(&field.name));
    base.save(mind, &summary, Vec::new())?;
    Ok(facts(&field))
}

/// Saves `changes` of the choice of the arguments, which `edit` makes.
fn change_choice(
    mind: &Mind,
    args: &Args,
    verb: &str,
    edit: impl Fn(&Base, &mind_core::Choice) -> Vec<Change>,
) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let field = base.field(args.need("field"))?;
    let choice = base.choice(&field, args.need("choice"))?;
    base.push(edit(&base, &choice));
    let (choice, field) = (quoted(&choice.name), quoted(&field.name));
    let summary = format!("{verb} the choice {choice} of the field {field}");
    base.save(mind, &summary, Vec::new())?;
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
