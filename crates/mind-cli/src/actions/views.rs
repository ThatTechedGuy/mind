//! What: This file is responsible for the actions on the views of a database. It also reads and writes a
//! filter and a sort as a text, such as "Status is Done" and "Price descending".
//! Why: an assistant knows the words that the app shows. A filter as JSON would need the ids of the field
//! and of the choice.
//! How: the text of a filter starts with the name or the id of a field. The longest name that fits wins, and
//! then the longest test, thus "Due is not empty" is not the test "is not".

use mind_core::{Direction, Field, FieldKind, Filter, FilterTest, Layout, Sort, View};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    args::Args,
    databases::Base,
    question::{differences, quoted},
};
use crate::mind::{Failure, Mind, Result};

/// The names of the layouts.
pub const LAYOUTS: &[&str] = &["table", "board"];

/// The words after the name of a field in a sort.
const DIRECTIONS: [(&str, Direction); 2] = [
    (" ascending", Direction::Ascending),
    (" descending", Direction::Descending),
];

/// The rest of `text` after `start`, with no difference between capital and small letters. `None` when it
/// starts with something else, or when a word goes on after `start`.
fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let (mut rest, mut wanted) = (text.chars(), start.chars().flat_map(char::to_lowercase));
    let mut next = wanted.next();
    while next.is_some() {
        for letter in rest.next()?.to_lowercase() {
            if next != Some(letter) {
                return None;
            }
            next = wanted.next();
        }
    }
    let rest = rest.as_str();
    (rest.is_empty() || rest.starts_with(' ')).then_some(rest.trim())
}

/// Reads a filter, such as "Price is more than 5".
fn filter(base: &Base, text: &str) -> Result<Filter> {
    let fields = base.content.fields().iter();
    let mut starts: Vec<(usize, &Field, &str)> = fields
        .flat_map(|field| {
            [
                (field, field.name.clone()),
                (field, Uuid::from(field.id).into()),
            ]
        })
        .filter_map(|(field, name)| Some((name.len(), field, after(text.trim(), &name)?)))
        .collect();
    starts.sort_by_key(|(length, _, _)| *length);
    let (field, rest) = match starts[..] {
        [.., (one, _, _), (other, field, _)] if one == other => {
            let name = &field.name;
            return Err(Failure::new(format!(
                "more than one field has the name “{name}”. Give the id, which `database read` shows"
            )));
        }
        [.., (_, field, rest)] => (field, rest),
        [] => {
            let start = "starts with no field of the database";
            return Err(Failure::new(format!("the filter “{text}” {start}")));
        }
    };
    let tests = FilterTest::of(field.kind).iter();
    let starts = tests.filter_map(|test| Some((*test, after(rest, test.name(field.kind))?)));
    let Some((test, rest)) = starts.max_by_key(|(test, _)| test.name(field.kind).len()) else {
        let tests = FilterTest::of(field.kind).iter();
        let tests: Vec<&str> = tests.map(|test| test.name(field.kind)).collect();
        let (name, tests) = (&field.name, tests.join(", "));
        return Err(Failure::new(format!(
            "“{text}” has no test. After “{name}” comes one of: {tests}"
        )));
    };
    let value = match test.needs_value() {
        false if rest.is_empty() => None,
        false => {
            return Err(Failure::new(format!(
                "“{text}” has a value, but needs none"
            )));
        }
        true => {
            let read = base.content.read_new(&base.tree, field, rest);
            let (value, new_choices) = read.map_err(Failure::new)?;
            if !new_choices.is_empty() {
                let name = &field.name;
                return Err(Failure::new(format!("“{name}” has no choice “{rest}”")));
            }
            // "No" of a checkbox has no value in Mind.
            if value.is_none() {
                let name = &field.name;
                return Err(Failure::new(match field.kind {
                    FieldKind::Checkbox => format!("write “{name} is not Yes” for “{text}”"),
                    _ => format!("“{text}” needs a value"),
                }));
            }
            value
        }
    };
    Ok(Filter {
        field: field.id,
        test,
        value,
    })
}

/// Reads a sort, such as "Price" or "Price descending".
fn sort(base: &Base, text: &str) -> Result<Sort> {
    let whole = base.field(text);
    for (end, direction) in DIRECTIONS {
        if let Some(name) = text.strip_suffix(end) {
            let field = base.field(name);
            // A field can have the name "Going ascending".
            if field.is_ok() || whole.is_err() {
                let field = field?.id;
                return Ok(Sort { field, direction });
            }
        }
    }
    Ok(Sort {
        field: whole?.id,
        direction: Direction::Ascending,
    })
}

/// Gives `view` the filters, the sorts, the group, and the hidden fields of the arguments.
pub fn set(base: &Base, args: &Args, view: &mut View) -> Result<()> {
    let settings = &mut view.settings;
    if let Some(filters) = args.texts("filters") {
        let filters = filters.into_iter().map(|text| filter(base, text));
        settings.filters = filters.collect::<Result<_>>()?;
    }
    if let Some(sorts) = args.texts("sorts") {
        let sorts = sorts.into_iter().map(|text| sort(base, text));
        settings.sorts = sorts.collect::<Result<_>>()?;
    }
    if let Some(hidden) = args.texts("hidden") {
        let hidden = hidden.into_iter().map(|name| Ok(base.field(name)?.id));
        settings.hidden = hidden.collect::<Result<_>>()?;
    }
    match args.text("group") {
        None => {}
        Some("") => settings.group = None,
        Some(name) => {
            let field = base.field(name)?;
            let mut fields = base.content.group_fields(view.layout);
            if !fields.any(|known| known.id == field.id) {
                return Err(Failure::new(format!("a view cannot group by “{name}”")));
            }
            settings.group = Some(field.id);
        }
    }
    Ok(())
}

/// The id and the settings of `view`, with the texts that `set` reads.
pub fn view_facts(base: &Base, view: &View) -> Value {
    let name = |field: &Field| base.name(field);
    let filters = view.settings.filters.iter().filter_map(|filter| {
        let field = base.content.field(filter.field)?;
        let value = [filter.value.as_ref()];
        let value = base.content.exact_texts(&base.tree, field, value).concat();
        let test = filter.test.name(field.kind);
        Some(format!("{} {test} {value}", name(field)).trim().to_owned())
    });
    let sorts = view.settings.sorts.iter().filter_map(|sort| {
        let field = base.content.field(sort.field)?;
        let (end, _) = DIRECTIONS[usize::from(sort.direction == Direction::Descending)];
        Some(format!("{}{end}", name(field)))
    });
    let hidden = view.settings.hidden.iter();
    let hidden = hidden.filter_map(|id| base.content.field(*id)).map(name);
    json!({
        "id": Uuid::from(view.id).to_string(),
        "name": view.name,
        "layout": view.layout.name().to_lowercase(),
        "group": base.content.group_field(view).map(name),
        "filters": filters.collect::<Vec<_>>(),
        "sorts": sorts.collect::<Vec<_>>(),
        "hidden": hidden.collect::<Vec<_>>(),
    })
}

/// The layout of the arguments.
fn layout(args: &Args) -> Option<Layout> {
    let name = args.text("layout")?;
    Layout::ALL
        .into_iter()
        .find(|layout| layout.name().to_lowercase() == name)
}

pub fn new(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let (id, changes) = base.content.add_view(layout(args).unwrap_or(Layout::Table));
    base.push(changes);
    save(mind, args, base, id, None)
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let old = base.view(args.need("view"))?;
    let (id, old) = (old.id, view_facts(&base, &old));
    if let Some(layout) = layout(args) {
        // A board needs a field of one choice for its columns.
        if base.content.group_fields(layout).next().is_none() && layout == Layout::Board {
            base.push(base.content.add_status());
        }
        base.push(base.content.edit_view(id, |view| view.layout = layout));
    }
    save(mind, args, base, id, Some(old))
}

/// Gives the view `id` the name and the settings of the arguments, and saves the database. `old` has the facts
/// of a view that is not new.
fn save(
    mind: &Mind,
    args: &Args,
    mut base: Base,
    id: mind_core::ViewId,
    old: Option<Value>,
) -> Result<Value> {
    if let Some(name) = args.line("name") {
        base.push(base.content.rename_view(id, &name));
    }
    let view = base.content.view(id).cloned();
    let mut view = view.expect("the view is in the content");
    set(&base, args, &mut view)?;
    let settings = view.settings.clone();
    base.push(base.content.edit_view(id, |view| view.settings = settings));
    let new = view_facts(&base, &view);
    // Only the parts that change, thus the user can change another part during the question.
    let parts = old.iter().filter_map(Value::as_object).flatten();
    let lost = parts.filter(|(name, value)| new[name.as_str()] != **value);
    let lost: Vec<_> = lost.map(|(_, value)| value.to_string()).collect();
    let verb = if old.is_some() { "Change" } else { "Add" };
    let old = old.unwrap_or_else(|| json!({ "id": new["id"], "name": view.name }));
    let mut more = differences(&old, &new);
    let fields = base.content.fields().iter();
    for field in fields.filter(|field| base.known.field(field.id).is_none()) {
        // The id of a new field is new in each start of the action. The user knows only the name.
        more = more.replace(&Uuid::from(field.id).to_string(), &field.name);
        more += &format!(". It also adds the field {}", quoted(&field.name));
    }
    let name = quoted(old["name"].as_str().unwrap_or_default());
    base.save(
        mind,
        &format!("{verb} the view {name}"),
        &more,
        lost,
        Vec::new(),
    )?;
    Ok(new)
}

pub fn remove(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let view = base.view(args.need("view"))?;
    let changes = base.content.remove_view(view.id);
    if changes.is_empty() {
        return Err(Failure::new(
            "a database must have one view, thus the last one stays",
        ));
    }
    let lost = view_facts(&base, &view).to_string();
    base.push(changes);
    let what = format!("Remove the view {}", quoted(&view.name));
    base.save(mind, &what, "", lost, Vec::new())?;
    Ok(json!({ "id": Uuid::from(view.id).to_string(), "name": view.name }))
}
