//! The vault data set: a folder of pages and child pages, a database, attachments, and `.mind/`.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::assets;
use crate::blocks::{self, Names};
use crate::database;
use crate::random::{Random, Seed};
use crate::words::{self, Titles};

/// The name of the database folder.
const DATABASE: &str = "Tasks";
/// One page in 20 is a row of the database.
const PAGES_PER_ROW: usize = 20;
/// One image for each 500 pages, but 1 to 100 images.
const PAGES_PER_IMAGE: usize = 500;
/// The deepest child page has 4 parents.
const MAX_DEPTH: usize = 4;

/// The number of pages in a vault, including the database rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageCount(usize);

impl PageCount {
    /// 50,000 pages: the vault of the search speed tests (tech plan section 6).
    pub const SPEED_TEST: Self = Self(50_000);

    /// Makes a page count.
    pub const fn new(pages: usize) -> Self {
        Self(pages)
    }

    /// Returns the number of pages.
    pub const fn get(self) -> usize {
        self.0
    }
}

/// One page of the folder tree, before it is written.
#[derive(Debug)]
struct TreePage {
    title: String,
    /// The `.md` file, relative to the vault.
    file: PathBuf,
    /// The folder of the child pages, relative to the vault.
    folder: PathBuf,
    /// 0 for a top-level page.
    depth: usize,
    /// The indexes of the child pages in the tree.
    children: Vec<usize>,
}

/// Writes a vault of `pages` pages in the folder `root` and returns the page files.
///
/// The vault has the layout of tech plan section 2:
///
/// - Top-level pages and child pages to depth 4. A page with child pages has a folder with its
///   name. Half of these folders have an `_order.yml` that lists some of the child pages.
/// - One page in 20 is a row of the database `Tasks/`, which has a `_db.yml`.
/// - PNG attachments in `_assets/<hash>.png`, which image blocks refer to.
/// - `.mind/favorites.yml` and `.mind/settings.yml`.
///
/// Each page has 3–30 mixed blocks with `[[...]]` links to other pages, and most pages have
/// YAML properties. Titles are unique when the file system ignores case. The returned paths are
/// relative to `root` and include the database rows.
///
/// # Errors
///
/// Returns an error if a folder or a file cannot be written.
pub fn write_vault(root: &Path, pages: PageCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    let mut random = Random::new(seed);
    let titles = unique_titles(&mut random, pages.get());
    let rows = titles.len() / PAGES_PER_ROW;
    let (page_titles, row_titles) = titles.split_at(titles.len() - rows);

    fs::create_dir_all(root)?;
    let image_count = (titles.len() / PAGES_PER_IMAGE).clamp(1, 100);
    let images = assets::write_images(&root.join("_assets"), &mut random, image_count)?;
    let names = Names::new(&titles, &images);

    let tree = plan_tree(&mut random, page_titles);
    write_pages(root, &mut random, &tree, names)?;
    write_orders(root, &mut random, &tree)?;
    let mut files: Vec<PathBuf> = tree.into_iter().map(|page| page.file).collect();
    if !row_titles.is_empty() {
        let dir = Path::new(DATABASE);
        let rows = database::write_rows(&root.join(dir), row_titles, &titles, &mut random)?;
        files.extend(rows.into_iter().map(|row| dir.join(row)));
    }
    write_settings(&root.join(".mind"), &mut random, &files)?;
    Ok(files)
}

/// Returns `count` titles. No title is the name of the database folder.
fn unique_titles(random: &mut Random, count: usize) -> Vec<String> {
    let mut titles = Titles::default();
    titles.reserve(DATABASE);
    (0..count).map(|_| titles.next(random)).collect()
}

/// Gives each page a parent among the earlier pages, or no parent.
fn plan_tree(random: &mut Random, titles: &[String]) -> Vec<TreePage> {
    let mut tree: Vec<TreePage> = Vec::with_capacity(titles.len());
    for title in titles {
        let (dir, depth) = match choose_parent(random, &tree) {
            Some(parent) => {
                let index = tree.len();
                tree[parent].children.push(index);
                (tree[parent].folder.clone(), tree[parent].depth + 1)
            }
            None => (PathBuf::new(), 0),
        };
        tree.push(TreePage {
            title: title.clone(),
            file: dir.join(format!("{title}.md")),
            folder: dir.join(title),
            depth,
            children: Vec::new(),
        });
    }
    tree
}

/// Returns a parent for 6 pages in 10, if the parent is not at the deepest level.
fn choose_parent(random: &mut Random, tree: &[TreePage]) -> Option<usize> {
    if tree.is_empty() || !random.chance(60) {
        return None;
    }
    let parent = random.between(0..=tree.len() - 1);
    (tree[parent].depth < MAX_DEPTH).then_some(parent)
}

fn write_pages(
    root: &Path,
    random: &mut Random,
    tree: &[TreePage],
    names: Names<'_>,
) -> io::Result<()> {
    let mut folders = HashSet::new();
    for page in tree {
        let folder = page.file.parent().unwrap_or(Path::new(""));
        if folders.insert(folder) {
            fs::create_dir_all(root.join(folder))?;
        }
        fs::write(root.join(&page.file), page_text(random, names))?;
    }
    Ok(())
}

/// Returns the text of one page: YAML properties for 6 pages in 10, then 3–30 blocks.
fn page_text(random: &mut Random, names: Names<'_>) -> String {
    let properties = if random.chance(60) {
        properties(random) + "\n"
    } else {
        String::new()
    };
    let count = random.between(3..=30);
    let body = blocks::markdown(random, count, names);
    format!("{properties}{body}\n")
}

/// Returns YAML properties with the lines `---` around them. Some have tags, aliases, or a
/// comment, which the app must keep.
fn properties(random: &mut Random) -> String {
    let mut lines = vec![
        String::from("---"),
        format!("created: {}", words::date(random)),
    ];
    if random.chance(50) {
        lines.push(String::from("tags:"));
        for _ in 0..random.between(1..=3) {
            lines.push(format!("  - {}", words::word(random)));
        }
    }
    if random.chance(20) {
        lines.push(format!("aliases:\n  - {}", words::title(random)));
    }
    if random.chance(10) {
        lines.push(String::from("# A comment that the app must keep."));
    }
    lines.push(String::from("---\n"));
    lines.join("\n")
}

/// Writes `_order.yml` in half of the folders. It lists 7 child pages in 10, in their order of
/// creation. The other child pages come after the list.
fn write_orders(root: &Path, random: &mut Random, tree: &[TreePage]) -> io::Result<()> {
    for page in tree.iter().filter(|page| !page.children.is_empty()) {
        if !random.chance(50) {
            continue;
        }
        let order: String = page
            .children
            .iter()
            .filter(|_| random.chance(70))
            .map(|&child| format!("- {}\n", tree[child].title))
            .collect();
        fs::write(root.join(&page.folder).join("_order.yml"), order)?;
    }
    Ok(())
}

/// Writes `favorites.yml` with up to 8 pages, and `settings.yml`, in the folder `dir`.
fn write_settings(dir: &Path, random: &mut Random, files: &[PathBuf]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let favorites: String = (0..files.len().min(8))
        .map(|_| {
            let file = random.pick(files).to_string_lossy().replace('\\', "/");
            format!("- \"{file}\"\n")
        })
        .collect();
    fs::write(dir.join("favorites.yml"), favorites)?;
    fs::write(dir.join("settings.yml"), "theme: system\n")
}
