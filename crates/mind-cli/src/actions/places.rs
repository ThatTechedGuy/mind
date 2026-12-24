//! What: This file is responsible for the actions on the places of pages: a move in the tree, the Trash, and
//! the favourites.
//! Why: these actions change where a page shows, and not what it has.
//! How: the rules of a move are those of a drag in the app: the core moves a page to a spot of the tree. An
//! assistant cannot delete a page for ever. The core also refuses it.

use std::collections::BTreeSet;

use futures_executor::block_on;
use mind_core::{DropSpot, PageId, PageTree, PagesService, TreeRow, date_time};
use serde_json::{Value, json};

use super::{
    args::Args,
    pages::{id, page, part},
    question::quoted,
};
use crate::mind::{Failure, Mind, Result, page_of, title};

pub fn move_to(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let moved = page_of(&tree, args.need_page("page")?)?;
    let name = quoted(title(moved));
    let row = |place: &str| -> Result<Option<(TreeRow, String)>> {
        let Some(next) = args.page(place)? else {
            return Ok(None);
        };
        let row = TreeRow {
            id: next,
            depth: 0,
            open: None,
        };
        Ok(Some((row, quoted(title(page_of(&tree, next)?)))))
    };
    // The page goes to the page that has `next`.
    let parent = |next: TreeRow| match tree.parent(next.id).and_then(|parent| tree.page(parent)) {
        Some(parent) => format!(" in {}", quoted(title(parent))),
        None => String::new(),
    };
    let (spot, place) = match (row("before")?, row("after")?, row("inside")?) {
        (None, None, None) => (DropSpot::End, "to the end of the top level".to_owned()),
        (Some((row, next)), None, None) => (
            DropSpot::Above(row),
            format!("before {next}{}", parent(row)),
        ),
        (None, Some((row, last)), None) => {
            (DropSpot::Below(row), format!("after {last}{}", parent(row)))
        }
        (None, None, Some((row, parent))) => (DropSpot::Inside(row), format!("into {parent}")),
        _ => {
            return Err(Failure::new(
                "give only one of “before”, “after”, and “inside”",
            ));
        }
    };
    if !tree.can_drop(moved.id(), spot) {
        return Err(Failure::new(
            "the page is at this place now, or the place is inside the page itself",
        ));
    }
    // Two pages can have one name, and the user can move `next` from one to the other.
    let parent = match spot {
        DropSpot::Above(row) | DropSpot::Below(row) => tree.parent(row.id),
        _ => None,
    };
    mind.change(&format!("Move {name} {place}"), parent, |db| {
        PagesService::new(db).move_page(moved.id(), spot)
    })?;
    Ok(page(moved))
}

/// The titles of the pages `ids`, for a question.
fn titles(tree: &PageTree, ids: &[PageId]) -> Result<String> {
    let titles = ids.iter().map(|&id| Ok(quoted(title(page_of(tree, id)?))));
    Ok(titles.collect::<Result<Vec<_>>>()?.join(", "))
}

/// JSON with the ids `pages`.
fn ids(pages: impl IntoIterator<Item = PageId>) -> Value {
    json!({ "pages": pages.into_iter().map(id).collect::<Vec<_>>() })
}

pub fn trash(mind: &Mind, args: &Args) -> Result<Value> {
    let pages = args.pages("pages")?;
    let tree = mind.tree()?;
    let mut summary = format!("Move {} to the Trash", titles(&tree, &pages)?);
    // The pages inside go also. The rows of a database are pages.
    let mut inside = BTreeSet::from_iter(tree.with_pages_inside(&pages));
    inside.retain(|page| !pages.contains(page));
    match inside.len() {
        0 => {}
        1 => summary += ", with 1 page inside",
        count => summary += &format!(", with {count} pages inside"),
    }
    let gone = mind.change(&summary, inside, |db| PagesService::new(db).trash(pages))?;
    Ok(ids(gone))
}

pub fn trashed(mind: &Mind, args: &Args) -> Result<Value> {
    let text = args.text("text").unwrap_or_default();
    let trashed = block_on(mind.pages().trashed(text))?;
    Ok(part(args, "pages", &trashed, |trashed| {
        let mut value = page(trashed.page());
        value["trashed"] = date_time(trashed.trashed()).into();
        value["inside"] = trashed.inside().into();
        value
    }))
}

pub fn restore(mind: &Mind, args: &Args) -> Result<Value> {
    let wanted = args.pages("pages")?;
    let trashed = block_on(mind.pages().trashed(""))?;
    let (mut pages, mut names) = (Vec::new(), Vec::new());
    for id in wanted {
        let found = trashed.iter().find(|trashed| trashed.page().id() == id);
        let found = found.ok_or_else(|| Failure::new("the Trash has no page with this id"))?;
        // The pages that went to the Trash with it come back with it.
        pages.extend(found.step());
        names.push(quoted(title(found.page())));
    }
    let summary = format!("Restore {} from the Trash", names.join(", "));
    let back = mind.change(&summary, (), |db| PagesService::new(db).restore(pages))?;
    Ok(ids(back.iter().map(|page| page.id())))
}

pub fn favourites(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let pages = tree.favourites().iter().map(|&id| page_of(&tree, id));
    let pages = pages.collect::<Result<Vec<_>>>()?;
    Ok(part(args, "pages", &pages, |shown| page(shown)))
}

/// Adds the pages to the favourites, or removes them.
fn set_favourites(mind: &Mind, args: &Args, favourite: bool) -> Result<Value> {
    let pages = args.pages("pages")?;
    let names = titles(&mind.tree()?, &pages)?;
    let summary = match favourite {
        true => format!("Add {names} to the favourites"),
        false => format!("Remove {names} from the favourites"),
    };
    let changed = mind.change(&summary, (), |db| {
        PagesService::new(db).set_favourites(pages, favourite)
    })?;
    Ok(ids(changed.into_iter().map(|(id, _)| id)))
}

pub fn add_favourites(mind: &Mind, args: &Args) -> Result<Value> {
    set_favourites(mind, args, true)
}

pub fn remove_favourites(mind: &Mind, args: &Args) -> Result<Value> {
    set_favourites(mind, args, false)
}

pub fn move_favourite(mind: &Mind, args: &Args) -> Result<Value> {
    let tree = mind.tree()?;
    let moved = page_of(&tree, args.need_page("page")?)?;
    let favourites = tree.favourites();
    let (gap, place) = match args.page("before")? {
        None => (Some(favourites.len()), "to the end".to_owned()),
        Some(next) => {
            let gap = favourites.iter().position(|&id| id == next);
            let next = quoted(title(page_of(&tree, next)?));
            (gap, format!("before {next}"))
        }
    };
    let places = gap.and_then(|gap| tree.favourites_after_drop(moved.id(), gap));
    let places = places.ok_or_else(|| {
        Failure::new("a page is not a favourite, or the page is at this place now")
    })?;
    let summary = format!("Move {} {place} in the favourites", quoted(title(moved)));
    mind.change(&summary, (), |db| {
        PagesService::new(db).set_favourite_places(places)
    })?;
    Ok(page(moved))
}
