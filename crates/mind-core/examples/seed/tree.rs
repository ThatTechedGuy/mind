//! What: This file is responsible for the page tree of the seed. The tree has 50,000 pages, 8 levels
//! deep. One of them has 5,000 pages inside it. 5,000 of the pages are favourites.
//! Why: the speed check of the sidebar needs many more pages than a person makes. A database for
//! normal work stays small, thus the seed adds the tree only when the user asks for it.
//! How: one page at the top level has all the others inside it. Each page gets 5 pages inside it,
//! until there are enough pages. The app keeps the open pages in its preferences file, and not in
//! the database. Thus the seed also writes that file next to the database, with all the pages open
//! in the two sections. It does not change a file that is there.

use std::{error::Error, fs, path::Path};

use futures_executor::block_on;
use mind_core::{PageId, PagesService};

use super::long_note::paragraph;

/// The number of pages in the tree.
const PAGES: usize = 50_000;

/// The number of pages inside the page with many pages.
const CHILDREN: usize = 5_000;

/// The number of pages inside each other page. With 5, the 45,000 other pages have 8 levels.
const BRANCHES: usize = 5;

/// One page of each group of this size is a favourite, which gives 5,000 favourites.
const FAVOURITE_GROUP: usize = 9;

/// Adds the tree to the database at `path`, and opens all its pages in the preferences file.
pub fn add(pages: &PagesService, path: &Path) -> Result<(), Box<dyn Error>> {
    let page = |parent: Option<PageId>, title: &str| -> Result<PageId, Box<dyn Error>> {
        let id = block_on(pages.create(parent))?.id();
        block_on(pages.rename(id, title))?;
        Ok(id)
    };
    let top = page(None, "50,000 pages")?;
    let many = page(Some(top), "5,000 pages inside")?;
    for number in 1..=CHILDREN {
        page(Some(many), &title(number))?;
    }
    // The pages go in one level after the other, thus the parent of each page is there before it.
    let mut ids = vec![top];
    for number in 1..PAGES - CHILDREN - 1 {
        ids.push(page(Some(ids[(number - 1) / BRANCHES]), &title(number))?);
    }
    let favourites = ids.iter().skip(1).step_by(FAVOURITE_GROUP).copied();
    block_on(pages.set_favourites(favourites.collect(), true))?;

    let preferences = path.with_file_name("preferences");
    if preferences.exists() {
        println!(
            "Kept {}, thus the pages of the tree are closed.",
            preferences.display()
        );
    } else {
        let parents = ids.len().div_ceil(BRANCHES);
        let open: Vec<String> = ids[..parents]
            .iter()
            .chain([&many])
            .map(PageId::to_string)
            .collect();
        let open = open.join(",");
        fs::write(
            preferences,
            format!("open_pages = {open}\nopen_favourites = {open}\n"),
        )?;
    }
    Ok(())
}

/// The title of page `number`: its number and 1 to 6 words, thus some titles do not fit in the
/// sidebar.
fn title(number: usize) -> String {
    let words: Vec<_> = paragraph(number)
        .split(' ')
        .take(2 + number % 6)
        .map(str::to_owned)
        .collect();
    words.join(" ")
}
