//! What: This file is responsible for the actions on whole pages: list, find, facts, make, rename, icon,
//! copy, and links.
//! Why: these actions change no text of a page, thus they do not need its Markdown.
//! How: each function reads the tree of the pages, and then makes one call of the pages service. A new page
//! can have text, thus `new` reads Markdown as the actions on the text do.

use std::{collections::BTreeSet, ops::Range};

use futures_executor::block_on;
use mind_core::{
    AssetsService, Page, PageId, PageQuery, PageTree, PagesService, date_time, markdown,
};
use mind_editor::{Block, BlockId, Document, link};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{args::Args, question::quoted};
use crate::mind::{Failure, Mind, Result, page_of, title};

/// The pages that a list gives when the assistant does not tell a number.
pub const LIMIT: usize = 200;

/// The id of `page` as JSON.
pub fn id(page: PageId) -> Value {
    Uuid::from(page).to_string().into()
}

/// What a list tells of `page`. A value that most pages do not have is not there.
pub fn page(page: &Page) -> Value {
    let mut value = json!({ "id": id(page.id()), "title": page.title() });
    if let Some(icon) = page.icon() {
        value["icon"] = icon.into();
    }
    if page.is_database() {
        value["database"] = true.into();
    }
    value
}

/// The part of `count` things that the arguments `skip` and `limit` ask for.
pub fn range(args: &Args, count: usize, limit: usize) -> Range<usize> {
    let start = args.count("skip", 0).min(count);
    start..start.saturating_add(args.count("limit", limit)).min(count)
}

/// The part of `items` that the arguments ask for, as JSON with the number of all.
pub fn part<T>(args: &Args, name: &str, items: &[T], item: impl Fn(&T) -> Value) -> Value {
    let shown = &items[range(args, items.len(), LIMIT)];
    json!({ "total": items.len(), name: shown.iter().map(item).collect::<Vec<_>>() })
}

pub fn list(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let inside = args.page("inside")?;
    if let Some(inside) = inside {
        page_of(&tree, inside)?;
    }
    let mut pages = Vec::new();
    // The pages to show, the next one last, with their depths.
    let mut next: Vec<(PageId, usize)> = Vec::new();
    let children = |id, depth| tree.children(id).iter().rev().map(move |&id| (id, depth));
    next.extend(children(inside, 0));
    while let Some((id, depth)) = next.pop() {
        let page = page_of(&tree, id)?;
        pages.push((page, depth));
        // The rows of a database are not in the sidebar. `row list` gives them.
        if args.flag("all") && !page.is_database() {
            next.extend(children(Some(id), depth + 1));
        }
    }
    Ok(part(args, "pages", &pages, |&(shown, depth)| {
        let mut value = page(shown);
        let inside = tree.children(Some(shown.id())).len();
        if inside > 0 {
            value["inside"] = inside.into();
        }
        if depth > 0 {
            value["depth"] = depth.into();
        }
        value
    }))
}

pub fn find(mind: &Mind, args: &Args) -> Result<Value> {
    let limit = args.count("limit", 20);
    let query = PageQuery {
        text: args.need("text").to_owned(),
        favourites_only: args.flag("favourites"),
        ..PageQuery::default()
    };
    let (mut rows, mut after) = (Vec::new(), None);
    loop {
        let batch = block_on(mind.pages().find(query.clone(), after))?;
        after = batch.next;
        batch.append_to(&mut rows);
        if after.is_none() || rows.len() >= limit {
            break;
        }
    }
    let rows = rows.iter().take(limit).map(|row| {
        let mut value = page(row.page());
        value["edited"] = date_time(row.edited()).into();
        if let Some(line) = row.line() {
            value["line"] = (&*line.text).into();
        }
        value
    });
    Ok(json!({ "pages": rows.collect::<Vec<_>>() }))
}

pub fn info(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let shown = page_of(&tree, args.need_page("page")?)?;
    let stats = block_on(mind.pages().stats(shown.id()))?;
    let path: Vec<&str> = tree.path(shown.id()).into_iter().map(title).collect();
    let mut value = page(shown);
    value["path"] = path.join(" / ").into();
    value["inside"] = tree.parent(shown.id()).map_or(Value::Null, id);
    value["favourite"] = shown.favourite().is_some().into();
    value["created"] = date_time(shown.created()).into();
    value["edited"] = date_time(stats.edited()).into();
    value["words"] = stats.words().into();
    value["characters"] = stats.characters().into();
    Ok(value)
}

/// The parent of a new page, and its text for a question, such as " in “Work”".
pub fn place_inside(mind: &Mind, args: &Args) -> Result<(Option<PageId>, String)> {
    let Some(inside) = args.page("inside")? else {
        return Ok((None, String::new()));
    };
    let place = format!(" in {}", quoted(title(page_of(&mind.tree()?, inside)?)));
    Ok((Some(inside), place))
}

pub fn new(mind: &Mind, args: &Args) -> Result<Value> {
    let name = args.line("title").unwrap_or_default();
    let (inside, place) = place_inside(mind, args)?;
    let text = args.text("text").unwrap_or_default();
    let mut summary = format!("Make the page {}{place}", quoted(&name));
    if !text.is_empty() {
        summary += &format!(" with the text {}", quoted(text));
    }
    let mut blocks = markdown::read(text);
    if blocks.is_empty() {
        // Each page has at least one paragraph.
        blocks.push(Block::new(BlockId::new(), String::new()));
    }
    let text = block_on(AssetsService::new(mind.db()).fill_sizes(Document::new(blocks)))?;
    let made = mind.change(&summary, (), |db| {
        PagesService::new(db).add_text(&name, text, inside)
    })?;
    Ok(page(&made))
}

pub fn rename(mind: &Mind, args: &Args) -> Result<Value> {
    let name = args.line("title").unwrap_or_default();
    let mut renamed = page_of(&mind.tree()?, args.need_page("page")?)?.clone();
    let summary = format!("Rename {} to {}", quoted(title(&renamed)), quoted(&name));
    mind.change(&summary, renamed.title(), |db| {
        PagesService::new(db).rename(renamed.id(), &name)
    })?;
    mind.update_links()?;
    renamed.set_title(name);
    Ok(page(&renamed))
}

pub fn icon(mind: &Mind, args: &Args) -> Result<Value> {
    let new = args.line("icon").filter(|icon| !icon.trim().is_empty());
    let mut changed = page_of(&mind.tree()?, args.need_page("page")?)?.clone();
    let name = quoted(title(&changed));
    let summary = match (changed.icon().map(quoted), &new) {
        (None, None) => format!("Remove the icon of {name}"),
        (Some(old), None) => format!("Remove the icon {old} of {name}"),
        (None, Some(icon)) => format!("Give {name} the icon {}", quoted(icon)),
        (Some(old), Some(icon)) => {
            format!("Change the icon of {name} from {old} to {}", quoted(icon))
        }
    };
    mind.change(&summary, changed.icon(), |db| {
        PagesService::new(db).set_icon(changed.id(), new.as_deref())
    })?;
    changed.set_icon(new);
    Ok(page(&changed))
}

pub fn copy(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let old = page_of(&tree, args.need_page("page")?)?;
    let summary = format!("Copy {}", quoted(title(old)));
    let copy = mind.change(&summary, (), |db| PagesService::new(db).duplicate(old.id()))?;
    Ok(page(&copy.page))
}

pub fn links(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let of = page_of(&tree, args.need_page("page")?)?.id();
    let (_, text) = block_on(mind.pages().open(of))?;
    let links = text.blocks().iter().flat_map(|block| block.spans().iter());
    let to: BTreeSet<PageId> = links
        .filter_map(|span| link::page_of(span.style.link.as_ref()?))
        .map(PageId::from)
        .collect();
    let from = block_on(mind.pages().backlinks(of))?;
    Ok(json!({
        "to": to.into_iter().map(|to| linked(&tree, to)).collect::<Vec<_>>(),
        "from": from.iter().map(page).collect::<Vec<_>>(),
    }))
}

/// The page `to` of a link. It can be in the Trash or gone.
fn linked(tree: &PageTree, to: PageId) -> Value {
    match tree.page(to) {
        Some(shown) => page(shown),
        None => json!({ "id": id(to), "missing": true }),
    }
}

/// The page `id`, which must not be a database, because a database has no text.
pub fn page_with_text(mind: &Mind, id: PageId) -> Result<Page> {
    let found = page_of(&mind.tree()?, id)?.clone();
    match found.is_database() {
        true => Err(Failure::new(
            "this page is a database. Use the actions on databases and rows",
        )),
        false => Ok(found),
    }
}
