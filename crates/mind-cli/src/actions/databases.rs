//! What: This file is responsible for one database that an action works on. It also has the actions that make
//! a database and tell its fields, choices, and views.
//! Why: the actions on fields, rows, and views all open a database, find a part of it by name, and save
//! their changes in one transaction.
//! How: `Base` has the content of the database. `push` does changes in the memory and keeps them, thus the
//! next change of the same action sees them. `save` writes all of them. A part has an id, but its name is
//! easier for an assistant, thus both work.

use futures_executor::block_on;
use mind_core::{
    Change, Choice, DatabaseContent, DatabasesService, Field, FieldKind, PageId, PageTree, View,
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::{Args, quoted},
    pages::{id, page},
    views::view_facts,
};
use crate::mind::{Failure, Mind, Result, page_of, title};

/// An open database.
pub struct Base {
    pub id: PageId,
    pub title: String,
    pub tree: PageTree,
    pub content: DatabaseContent,
    changes: Vec<Change>,
}

impl Base {
    /// Opens the database of the argument `database`.
    pub fn open(mind: &Mind, args: &Args) -> Result<Self> {
        Self::of(mind, mind.tree()?, args.need_page("database")?)
    }

    /// Opens the database `id`.
    pub fn of(mind: &Mind, tree: PageTree, id: PageId) -> Result<Self> {
        let page = page_of(&tree, id)?;
        if !page.is_database() {
            return Err(Failure::new("this page is not a database"));
        }
        Ok(Self {
            id,
            title: title(page).to_owned(),
            content: block_on(DatabasesService::new(mind.db()).load(id))?,
            tree,
            changes: Vec::new(),
        })
    }

    /// Does `changes`, and keeps them for `save`.
    pub fn push(&mut self, changes: Vec<Change>) {
        self.content.apply(changes.clone());
        self.changes.extend(changes);
    }

    /// The changes to save.
    pub fn take(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// Writes the changes, and gives the rows of `titles` new titles, in one transaction.
    pub fn save(
        &mut self,
        mind: &Mind,
        summary: &str,
        titles: Vec<(PageId, String)>,
    ) -> Result<()> {
        let changes = self.take();
        if changes.is_empty() && titles.is_empty() {
            return Ok(());
        }
        mind.change(&format!("{summary} in {}", quoted(&self.title)), |db| {
            DatabasesService::new(db).save(self.id, changes.clone(), titles.clone())
        })
    }

    /// The field `wanted`, an id or a name.
    pub fn field(&self, wanted: &str) -> Result<Field> {
        find(self.content.fields(), "field", wanted, |field| {
            (field.id.into(), &field.name)
        })
        .cloned()
    }

    /// The choice `wanted` of the field `field`, an id or a name.
    pub fn choice(&self, field: &Field, wanted: &str) -> Result<Choice> {
        let choices = self.content.choices(field.id);
        let found = find(&choices, "choice", wanted, |choice| {
            (choice.id.into(), &choice.name)
        });
        found.map(|&choice| choice.clone())
    }

    /// The view `wanted`, an id or a name.
    pub fn view(&self, wanted: &str) -> Result<View> {
        find(self.content.views(), "view", wanted, |view| {
            (view.id.into(), &view.name)
        })
        .cloned()
    }
}

/// The one of `parts` with the id or the name `wanted`. Two parts can have one name: then only the id works.
fn find<'a, T>(
    parts: &'a [T],
    what: &str,
    wanted: &str,
    facts: impl Fn(&T) -> (Uuid, &str),
) -> Result<&'a T> {
    let id = Uuid::try_parse(wanted.trim()).ok();
    let is_it = |part: &&T| {
        let (own, name) = facts(part);
        id == Some(own) || name.to_lowercase() == wanted.trim().to_lowercase()
    };
    let found: Vec<&T> = parts.iter().filter(is_it).collect();
    match found[..] {
        [one] => Ok(one),
        [] => {
            let names: Vec<&str> = parts.iter().map(|part| facts(part).1).collect();
            let names = names.join(", ");
            Err(Failure::new(format!(
                "there is no {what} “{wanted}”. There are: {names}"
            )))
        }
        _ => Err(Failure::new(format!(
            "there is more than one {what} “{wanted}”. Give the id, which `database read` shows"
        ))),
    }
}

/// The names of the types that a field can have. The names are those of the app.
pub const KINDS: &[&str] = &[
    "text",
    "number",
    "one choice",
    "many choices",
    "date",
    "checkbox",
    "web link",
    "link to pages",
];

/// The type with the name `name`. A link to pages needs the database `to`.
pub fn kind(tree: &PageTree, name: &str, to: Option<PageId>) -> Result<FieldKind> {
    let simple = FieldKind::SIMPLE.into_iter();
    match (simple.into_iter().find(|kind| kind_name(*kind) == name), to) {
        (Some(kind), None) => Ok(kind),
        (Some(_), Some(_)) => Err(Failure::new("only a link to pages takes “to”")),
        (None, Some(to)) if page_of(tree, to)?.is_database() => Ok(FieldKind::Relation(to)),
        (None, _) => Err(Failure::new("a link to pages needs a database in “to”")),
    }
}

/// The name of `kind` in the arguments.
fn kind_name(kind: FieldKind) -> String {
    kind.name().to_lowercase()
}

pub fn new(mind: &Mind, args: &Args) -> Result<Value> {
    let name = args.line("title").unwrap_or_default();
    let inside = args.page("inside")?;
    if let Some(inside) = inside {
        page_of(&mind.tree()?, inside)?;
    }
    let summary = format!("Make the database {}", quoted(&name));
    let made = mind.change(&summary, |db| DatabasesService::new(db).add(&name, inside))?;
    Ok(page(&made))
}

pub fn read(mind: &Mind, args: &Args) -> Result<Value> {
    let base = Base::open(mind, args)?;
    let fields = base.content.fields().iter().map(|field| {
        let mut value = json!({
            "id": Uuid::from(field.id).to_string(),
            "name": field.name,
            "kind": kind_name(field.kind),
        });
        if let Some(target) = field.kind.target() {
            value["to"] = id(target);
        }
        if field.kind.has_choices() {
            let choices = base.content.choices(field.id).into_iter();
            let choices = choices
                .map(|choice| json!({ "name": choice.name, "colour": choice.colour.name() }));
            value["choices"] = choices.collect();
        }
        value
    });
    let views = base.content.views().iter();
    Ok(json!({
        "id": id(base.id),
        "title": base.title,
        "rows": base.tree.children(Some(base.id)).len(),
        "fields": fields.collect::<Vec<_>>(),
        "views": views.map(|view| view_facts(&base, view)).collect::<Vec<_>>(),
    }))
}
