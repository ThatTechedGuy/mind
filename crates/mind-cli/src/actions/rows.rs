//! What: This file is responsible for the actions on the rows of a database: list, make, and edit.
//! Why: an assistant reads and writes the values as the texts that the app shows, thus it needs no ids of
//! choices and no other form for each type.
//! How: `DatabaseContent` turns a text into a value, as for a paste. A text that does not fit the type of
//! the field is an error, and nothing changes. A new name of a choice makes the choice. When two choices, two
//! pages, or two fields have one name, a list shows their ids: a text of a list always reads as the same
//! value. A row is a page, thus the actions on pages move, trash, and restore it.

use futures_executor::block_on;
use mind_core::{
    Change, DatabasesService, Field, FieldId, FieldKind, Layout, PageId, Value as CellValue,
    ViewSettings,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use super::{
    args::Args,
    databases::Base,
    pages::{LIMIT, id, page, range},
    question::{differences, quoted},
    views::set,
};
use crate::mind::{Failure, Mind, Result, page_of, title};

pub fn list(mind: &Mind, args: &Args) -> Result<Value> {
    let base = Base::open(mind, args)?;
    let mut view = match args.text("view") {
        Some(name) => base.view(name)?,
        None => {
            // All the rows, in the order of the table.
            let views = base.content.views();
            let mut view = views.first().cloned();
            if let Some(view) = &mut view {
                view.layout = Layout::Table;
                view.settings = ViewSettings::default();
            }
            view.ok_or_else(|| Failure::new("the database has no view"))?
        }
    };
    let own = std::mem::take(&mut view.settings.filters);
    set(&base, args, &mut view)?;
    // A row must pass the filters of the view and those of the arguments.
    view.settings.filters.extend(own);
    let groups = base.content.rows(&base.tree, &view).into_iter();
    let rows: Vec<PageId> = groups.flat_map(|group| group.rows).collect();
    let fields: Vec<&Field> = (base.content.shown_fields(&view))
        .filter(|field| field.kind != FieldKind::Title)
        .collect();
    let shown = &rows[range(args, rows.len(), LIMIT)];
    let values = values_of(&base, shown, &fields).into_iter();
    let shown = shown.iter().zip(values).map(|(&row, values)| {
        let title = base.tree.page(row).map_or("", |page| page.title());
        json!({ "id": id(row), "title": title, "values": values })
    });
    Ok(json!({ "total": rows.len(), "rows": shown.collect::<Vec<_>>() }))
}

/// The values of each of `rows`, as texts that `values` reads as the same values.
fn values_of(base: &Base, rows: &[PageId], fields: &[&Field]) -> Vec<Map<String, Value>> {
    let mut all = vec![Map::new(); rows.len()];
    for field in fields {
        let name = base.name(field);
        let values = rows.iter().map(|&row| base.content.value(row, field.id));
        let texts = base.content.exact_texts(&base.tree, field, values);
        for (values, text) in all.iter_mut().zip(texts) {
            if !text.is_empty() {
                values.insert(name.clone(), text.into());
            }
        }
    }
    all
}

/// What a question tells of the row `row` with the title `title`: the texts that the app shows. When two
/// things have one name, its id comes after it.
fn shown(base: &Base, row: PageId, title: &str) -> Value {
    let with_id = |text: &str, exact: &str| match exact == text || exact.is_empty() {
        true => text.to_owned(),
        false => format!("{text} ({exact})"),
    };
    let all = base.content.fields().iter().map(|field| {
        // Each choice and each page alone, thus each one gets its own id.
        let values: Vec<CellValue> = match base.content.value(row, field.id) {
            Some(CellValue::Choices(ids)) => {
                ids.iter().map(|&id| CellValue::Choices(vec![id])).collect()
            }
            Some(CellValue::Pages(ids)) => {
                ids.iter().map(|&id| CellValue::Pages(vec![id])).collect()
            }
            value => value.cloned().into_iter().collect(),
        };
        let exact = base
            .content
            .exact_texts(&base.tree, field, values.iter().map(Some));
        let texts = values.iter().zip(exact);
        let texts = texts
            .map(|(value, exact)| with_id(&base.content.value_text(&base.tree, value), &exact));
        let text = match field.kind {
            FieldKind::Title => title.to_owned(),
            _ => texts
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
        };
        (with_id(&field.name, &base.name(field)), text.into())
    });
    Value::Object(all.collect())
}

/// Reads the values of the arguments, and pushes the new choices to `base`. The title of the arguments
/// `values` also counts, because it is a field for the user.
fn values(base: &mut Base, args: &Args) -> Result<(Vec<Read>, Option<String>)> {
    let (mut read, mut name) = (Vec::new(), args.line("title"));
    for (field, text) in args.values("values") {
        let field = base.field(field)?;
        if field.kind == FieldKind::Title {
            name = Some(text.split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        let new = base.content.read_new(&base.tree, &field, text);
        let (value, choices) =
            new.map_err(|error| Failure::new(format!("{}: {error}", field.name)))?;
        base.push(choices);
        read.push((field.id, value));
    }
    Ok((read, name))
}

/// The new value of a field, or `None` to clear it.
type Read = (FieldId, Option<CellValue>);

pub fn new(mind: &Mind, args: &Args) -> Result<Value> {
    let mut base = Base::open(mind, args)?;
    let (values, name) = values(&mut base, args)?;
    let name = name.unwrap_or_default();
    let values = values.into_iter();
    let values: Vec<_> = values
        .filter_map(|(id, value)| Some((id, value?)))
        .collect();
    // The question reads the values from a row that only the memory has.
    let row = PageId::from(Uuid::nil());
    let was = shown(&base, row, &name);
    for (field, value) in &values {
        let change = Change::Value(row, *field, Some(value.clone()));
        base.content.apply(vec![change]);
    }
    let more = differences(&was, &shown(&base, row, &name));
    let summary = format!(
        "Add the row {} to {}{more}",
        quoted(&name),
        quoted(&base.title)
    );
    let (known, choices) = base.take();
    let made = mind.change(&summary, (), |db| {
        let databases = DatabasesService::new(db);
        databases.add_row_known(known, &name, values, choices)
    })?;
    Ok(page(&made))
}

/// The new value `new` of a link to pages, with the old pages that `list` does not show: one in the Trash, and
/// one that left the other database. The assistant does not know them, thus it cannot want them to go.
fn with_hidden(
    base: &Base,
    row: PageId,
    field: FieldId,
    new: Option<CellValue>,
) -> Option<CellValue> {
    let target = base
        .content
        .field(field)
        .and_then(|field| field.kind.target());
    match (base.content.value(row, field), new) {
        (Some(CellValue::Pages(old)), new) => {
            let mut new = match new {
                Some(CellValue::Pages(new)) => new,
                _ => Vec::new(),
            };
            let is_shown = |id: &PageId| base.tree.parent(*id) == target;
            let (shown, hidden): (Vec<PageId>, Vec<_>) = old.iter().partition(|id| is_shown(id));
            if new == shown {
                return Some(CellValue::Pages(old.clone()));
            }
            new.extend(hidden);
            (!new.is_empty()).then_some(CellValue::Pages(new))
        }
        (_, new) => new,
    }
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let row = page_of(&tree, args.need_page("row")?)?.clone();
    let database = tree.parent(row.id());
    let database = database.ok_or_else(|| Failure::new("this page is not a row of a database"))?;
    let mut base = Base::of(mind, tree, database)?;
    let was = shown(&base, row.id(), row.title());
    let (values, name) = values(&mut base, args)?;
    let mut lost = vec![row.title().to_owned()];
    for (field, value) in values {
        let value = with_hidden(&base, row.id(), field, value);
        lost.push(format!("{:?}", base.content.value(row.id(), field)));
        if base.content.value(row.id(), field) != value.as_ref() {
            base.push(vec![Change::Value(row.id(), field, value)]);
        }
    }
    let new = name.filter(|name| name != row.title());
    let is = shown(&base, row.id(), new.as_deref().unwrap_or(row.title()));
    let titles: Vec<_> = new.into_iter().map(|name| (row.id(), name)).collect();
    let what = format!("Change the row {}", quoted(title(&row)));
    base.save(mind, &what, &differences(&was, &is), lost, titles)?;
    mind.update_links()?;
    let changed = block_on(mind.pages().open(row.id()))?.0;
    Ok(page(&changed))
}
