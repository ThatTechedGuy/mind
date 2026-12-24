//! What: This file is responsible for the actions on the rows of a database: list, make, and edit.
//! Why: an assistant reads and writes the values as the texts that the app shows, thus it needs no ids of
//! choices and no other form for each type.
//! How: `DatabaseContent` turns a text into a value, as for a paste. A text that does not fit the type of
//! the field is an error, and nothing changes. A new name of a choice makes the choice. A row is a page,
//! thus the actions on pages move, trash, and restore it.

use futures_executor::block_on;
use mind_core::{
    Change, DatabasesService, Field, FieldId, FieldKind, Layout, PageId, Value as CellValue,
    ViewSettings,
};
use serde_json::{Map, Value, json};

use super::{
    args::{Args, quoted},
    databases::Base,
    pages::{id, page, part},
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
    Ok(part(args, "rows", &rows, |&row| {
        let values = fields.iter().filter_map(|field| {
            let text = base.content.text(&base.tree, row, field);
            (!text.is_empty()).then(|| (field.name.clone(), text.into()))
        });
        let shown = base.tree.page(row);
        json!({
            "id": id(row),
            "title": shown.map_or("", |page| page.title()),
            "values": values.collect::<Map<_, _>>(),
        })
    }))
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
    let choices = base.take();
    let summary = format!("Add the row {} to {}", quoted(&name), quoted(&base.title));
    let made = mind.change(&summary, |db| {
        let databases = DatabasesService::new(db);
        let (_, added) = databases.add_row_with(base.id, &name, values.clone(), choices.clone());
        added
    })?;
    Ok(page(&made))
}

pub fn edit(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let row = page_of(&tree, args.need_page("row")?)?.clone();
    let database = tree.parent(row.id());
    let database = database.ok_or_else(|| Failure::new("this page is not a row of a database"))?;
    let mut base = Base::of(mind, tree, database)?;
    let (values, name) = values(&mut base, args)?;
    for (field, value) in values {
        if base.content.value(row.id(), field) != value.as_ref() {
            base.push(vec![Change::Value(row.id(), field, value)]);
        }
    }
    let new = name.filter(|name| name != row.title());
    let titles: Vec<_> = new.into_iter().map(|name| (row.id(), name)).collect();
    base.save(
        mind,
        &format!("Change the row {}", quoted(title(&row))),
        titles,
    )?;
    mind.update_links()?;
    let changed = block_on(mind.pages().open(row.id()))?.0;
    Ok(page(&changed))
}
