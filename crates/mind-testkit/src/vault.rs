//! The vault data set: pages and child pages, a database, attachments, and `.mind/`.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::assets;
use crate::block_sequence::{self, LinkTargets};
use crate::database;
use crate::random::{RandomSource, Seed};
use crate::words::{self, UniqueTitles};

const DATABASE_FOLDER: &str = "Tasks";
/// One page in 20 is a row of the database.
const PAGES_PER_DATABASE_ROW: usize = 20;
/// The vault has one image for each 500 pages, with a minimum of 1 and a maximum of 100.
const PAGES_PER_IMAGE: usize = 500;
/// The deepest child page has 4 parent pages.
const MAX_PAGE_DEPTH: usize = 4;

/// The number of pages in a vault, with the database rows included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageCount(usize);

impl PageCount {
    /// The vault of the search speed tests in tech plan section 6 has 50,000 pages.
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

/// One page of the page tree, before the generator writes it.
#[derive(Debug)]
struct PageTreeEntry {
    title: String,
    /// The path is relative to the vault.
    page_file: PathBuf,
    /// The folder of the child pages, relative to the vault.
    child_folder: PathBuf,
    /// A top-level page has the depth 0.
    depth: usize,
    /// The positions of the child pages in the page tree.
    child_indexes: Vec<usize>,
}

/// Writes a vault of `pages` pages in the folder `root` and returns the page files.
///
/// The vault has the layout of tech plan section 2:
///
/// - Top-level pages, and child pages to the depth 4.
/// - A folder with the name of a page for each page with child pages.
///   Half of these folders have an `_order.yml` that lists some of the child pages.
/// - The database `Tasks/` with a `_db.yml`. One page in 20 is a row of this database.
/// - PNG attachments in `_assets/<hash>.png`. The image blocks refer to them.
/// - `.mind/favorites.yml` and `.mind/settings.yml`.
///
/// Each page has 3–30 mixed blocks with `[[...]]` links to other pages.
/// Most pages have YAML properties.
/// The titles are unique when the file system ignores case.
/// The returned paths are relative to `root`, and they include the database rows.
///
/// # Errors
///
/// Returns an error if the function cannot write a folder or a file.
pub fn write_vault(root: &Path, pages: PageCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    let mut random = RandomSource::new(seed);
    let titles = random_unique_titles(&mut random, pages.get());
    let row_count = titles.len() / PAGES_PER_DATABASE_ROW;
    let (page_titles, row_titles) = titles.split_at(titles.len() - row_count);

    fs::create_dir_all(root)?;
    let image_count = (titles.len() / PAGES_PER_IMAGE).clamp(1, 100);
    let image_files =
        assets::write_random_png_files(&root.join("_assets"), &mut random, image_count)?;
    let targets = LinkTargets::new(&titles, &image_files);

    let tree = random_page_tree(&mut random, page_titles);
    write_page_files(root, &mut random, &tree, targets)?;
    write_order_files(root, &mut random, &tree)?;
    let mut files: Vec<PathBuf> = tree.into_iter().map(|page| page.page_file).collect();
    if !row_titles.is_empty() {
        let dir = Path::new(DATABASE_FOLDER);
        let rows =
            database::write_database_folder(&root.join(dir), row_titles, &titles, &mut random)?;
        files.extend(rows.into_iter().map(|row| dir.join(row)));
    }
    let mind_folder = root.join(".mind");
    fs::create_dir_all(&mind_folder)?;
    write_favorites_file(&mind_folder, &mut random, &files)?;
    write_settings_file(&mind_folder)?;
    Ok(files)
}

/// Returns `count` unique titles.
///
/// No title is the name of the database folder.
fn random_unique_titles(random: &mut RandomSource, count: usize) -> Vec<String> {
    let mut titles = UniqueTitles::default();
    titles.reserve_title(DATABASE_FOLDER);
    (0..count)
        .map(|_| titles.random_unique_title(random))
        .collect()
}

/// Returns one entry for each title, in the order of the titles.
///
/// Each page gets a random parent among the earlier pages, or no parent.
fn random_page_tree(random: &mut RandomSource, titles: &[String]) -> Vec<PageTreeEntry> {
    let mut tree: Vec<PageTreeEntry> = Vec::with_capacity(titles.len());
    for title in titles {
        let (dir, depth) = match random_parent_index(random, &tree) {
            Some(parent) => {
                let index = tree.len();
                tree[parent].child_indexes.push(index);
                (tree[parent].child_folder.clone(), tree[parent].depth + 1)
            }
            None => (PathBuf::new(), 0),
        };
        tree.push(PageTreeEntry {
            title: title.clone(),
            page_file: dir.join(format!("{title}.md")),
            child_folder: dir.join(title),
            depth,
            child_indexes: Vec::new(),
        });
    }
    tree
}

/// Returns a parent for 6 pages in 10.
///
/// The function returns no parent if the random parent is at the maximum depth.
fn random_parent_index(random: &mut RandomSource, tree: &[PageTreeEntry]) -> Option<usize> {
    if tree.is_empty() || !random.succeeds_in_percent(60) {
        return None;
    }
    let parent = random.number_in(0..=tree.len() - 1);
    (tree[parent].depth < MAX_PAGE_DEPTH).then_some(parent)
}

/// Writes the page file of each entry, and makes the folders that the files need.
fn write_page_files(
    root: &Path,
    random: &mut RandomSource,
    tree: &[PageTreeEntry],
    targets: LinkTargets<'_>,
) -> io::Result<()> {
    let mut made_folders = HashSet::new();
    for page in tree {
        let folder = page.page_file.parent().unwrap_or(Path::new(""));
        if made_folders.insert(folder) {
            fs::create_dir_all(root.join(folder))?;
        }
        fs::write(
            root.join(&page.page_file),
            random_page_markdown(random, targets),
        )?;
    }
    Ok(())
}

/// Returns the text of one page.
///
/// Six pages in 10 start with YAML properties. Each page has 3–30 blocks.
fn random_page_markdown(random: &mut RandomSource, targets: LinkTargets<'_>) -> String {
    let properties = if random.succeeds_in_percent(60) {
        random_vault_page_properties_yaml(random) + "\n"
    } else {
        String::new()
    };
    let count = random.number_in(3..=30);
    let body = block_sequence::random_blocks_markdown(random, count, targets);
    format!("{properties}{body}\n")
}

/// Returns the YAML properties of one vault page between two `---` lines.
///
/// Each page has a `created` date. Some pages have tags, aliases, or a YAML comment. The app must keep the comment.
fn random_vault_page_properties_yaml(random: &mut RandomSource) -> String {
    let mut lines = vec![
        String::from("---"),
        format!("created: {}", words::random_date(random)),
    ];
    if random.succeeds_in_percent(50) {
        lines.push(String::from("tags:"));
        for _ in 0..random.number_in(1..=3) {
            lines.push(format!("  - {}", words::random_word(random)));
        }
    }
    if random.succeeds_in_percent(20) {
        lines.push(format!("aliases:\n  - {}", words::random_title(random)));
    }
    if random.succeeds_in_percent(10) {
        lines.push(String::from("# A comment that the app must keep."));
    }
    lines.push(String::from("---\n"));
    lines.join("\n")
}

/// Writes an `_order.yml` in one folder of child pages in 2.
fn write_order_files(
    root: &Path,
    random: &mut RandomSource,
    tree: &[PageTreeEntry],
) -> io::Result<()> {
    for page in tree.iter().filter(|page| !page.child_indexes.is_empty()) {
        if !random.succeeds_in_percent(50) {
            continue;
        }
        let order_yaml = random_order_yaml(random, page, tree);
        fs::write(root.join(&page.child_folder).join("_order.yml"), order_yaml)?;
    }
    Ok(())
}

/// Returns a list of 7 child pages in 10, in the order of their creation.
///
/// The app shows the child pages that are not in the list after the list.
fn random_order_yaml(
    random: &mut RandomSource,
    page: &PageTreeEntry,
    tree: &[PageTreeEntry],
) -> String {
    page.child_indexes
        .iter()
        .filter(|_| random.succeeds_in_percent(70))
        .map(|&child| format!("- {}\n", tree[child].title))
        .collect()
}

/// Writes `favorites.yml` with a maximum of 8 random pages in the folder `mind_folder`.
///
/// The same page can occur two times.
fn write_favorites_file(
    mind_folder: &Path,
    random: &mut RandomSource,
    files: &[PathBuf],
) -> io::Result<()> {
    let favorites: String = (0..files.len().min(8))
        .map(|_| {
            let file = random.pick_one(files).to_string_lossy().replace('\\', "/");
            format!("- \"{file}\"\n")
        })
        .collect();
    fs::write(mind_folder.join("favorites.yml"), favorites)
}

/// Writes `settings.yml` in the folder `mind_folder`.
fn write_settings_file(mind_folder: &Path) -> io::Result<()> {
    fs::write(mind_folder.join("settings.yml"), "theme: system\n")
}
