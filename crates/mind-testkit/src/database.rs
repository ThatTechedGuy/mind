//! The database data set: a folder with a `_db.yml` schema and one page for each row (PRD D1, D2).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::blocks::{self, Names};
use crate::random::{Random, Seed};
use crate::words::{self, Titles};

/// The options of the select property, with their colours.
const STATUS: &[(&str, &str)] = &[
    ("Not started", "gray"),
    ("In progress", "blue"),
    ("Blocked", "red"),
    ("Done", "green"),
];
/// The options of the multi-select property, with their colours.
const TAGS: &[(&str, &str)] = &[
    ("work", "blue"),
    ("home", "green"),
    ("urgent", "red"),
    ("idea", "yellow"),
    ("later", "gray"),
    ("errand", "orange"),
    ("reading", "brown"),
];

/// The views of `_db.yml`: a table and a board, with filter, sort, and group.
const VIEWS: &str = "\
views:
  - name: All
    type: table
    sort:
      - property: Due
        direction: ascending
  - name: Open by status
    type: board
    group: Status
    filter:
      - property: Done
        is: false
    sort:
      - property: Estimate
        direction: descending
";

/// The number of rows in a database.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RowCount(usize);

impl RowCount {
    /// 10,000 rows: the database of the filter speed test (build plan task 2.13).
    pub const SPEED_TEST: Self = Self(10_000);

    /// Makes a row count.
    pub const fn new(rows: usize) -> Self {
        Self(rows)
    }

    /// Returns the number of rows.
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Writes a database of `rows` rows in the folder `dir` and returns the row files, relative
/// to `dir`.
///
/// `_db.yml` has one property of each type of PRD D2 (text, number, select, multi-select, date,
/// checkbox, URL, relation), and a table view and a board view with filter, sort, and group.
/// The name of the database is the name of the folder. Each row is one `.md` page with its
/// values as YAML properties. Some rows have no value for a property, and some rows have blocks.
/// The relation links to other rows of the same database.
///
/// # Errors
///
/// Returns an error if a folder or a file cannot be written.
pub fn write_database(dir: &Path, rows: RowCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    let mut random = Random::new(seed);
    let mut titles = Titles::default();
    let row_titles: Vec<String> = (0..rows.get()).map(|_| titles.next(&mut random)).collect();
    write_rows(dir, &row_titles, &[], &mut random)
}

/// Writes `_db.yml` and one row page for each title, and returns the row files, relative to
/// `dir`. `pages` gives the titles for `[[...]]` links in the row blocks.
pub(crate) fn write_rows(
    dir: &Path,
    titles: &[String],
    pages: &[String],
    random: &mut Random,
) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let name = dir.file_name().map_or_else(
        || String::from("Database"),
        |name| name.to_string_lossy().into_owned(),
    );
    fs::write(dir.join("_db.yml"), schema(&name))?;
    let names = Names::new(pages, &[]);
    titles
        .iter()
        .map(|title| {
            let file = PathBuf::from(format!("{title}.md"));
            fs::write(dir.join(&file), row(random, titles, names))?;
            Ok(file)
        })
        .collect()
}

/// Returns the text of `_db.yml`.
fn schema(name: &str) -> String {
    let properties = [
        options_property("Status", "select", STATUS),
        options_property("Tags", "multi-select", TAGS),
        String::from("  Estimate:\n    type: number\n"),
        String::from("  Due:\n    type: date\n"),
        String::from("  Done:\n    type: checkbox\n"),
        String::from("  Link:\n    type: url\n"),
        String::from("  Notes:\n    type: text\n"),
        format!("  Blocked by:\n    type: relation\n    database: {name}\n"),
    ];
    format!(
        "# The schema and the views of the {name} database.\nname: {name}\nproperties:\n{}{VIEWS}",
        properties.concat()
    )
}

/// Returns a select or multi-select property with its options and their colours.
fn options_property(name: &str, kind: &str, options: &[(&str, &str)]) -> String {
    let mut out = format!("  {name}:\n    type: {kind}\n    options:\n");
    for (option, colour) in options {
        out.push_str(&format!(
            "      - name: {option}\n        color: {colour}\n"
        ));
    }
    out
}

/// Returns the text of one row page: its properties, then 1–6 blocks for 4 rows in 10.
fn row(random: &mut Random, titles: &[String], names: Names<'_>) -> String {
    let properties: String = [
        status(random),
        tags(random),
        estimate(random),
        due(random),
        Some(done(random)),
        link(random),
        notes(random),
        blocked_by(random, titles),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut out = format!("---\n{properties}---\n");
    if random.chance(40) {
        let count = random.between(1..=6);
        out.push_str(&format!("\n{}\n", blocks::markdown(random, count, names)));
    }
    out
}

fn status(random: &mut Random) -> Option<String> {
    random
        .chance(95)
        .then(|| format!("Status: {}\n", random.pick(STATUS).0))
}

fn tags(random: &mut Random) -> Option<String> {
    if !random.chance(80) {
        return None;
    }
    let count = random.between(1..=3);
    let lines: String = (0..count)
        .map(|_| format!("  - {}\n", random.pick(TAGS).0))
        .collect();
    Some(format!("Tags:\n{lines}"))
}

/// Returns a number from 0.0 to 40.0, with one decimal.
fn estimate(random: &mut Random) -> Option<String> {
    let tenths = random.between(0..=400);
    random
        .chance(85)
        .then(|| format!("Estimate: {}.{}\n", tenths / 10, tenths % 10))
}

fn due(random: &mut Random) -> Option<String> {
    random
        .chance(90)
        .then(|| format!("Due: {}\n", words::date(random)))
}

/// Returns the checkbox, which each row has.
fn done(random: &mut Random) -> String {
    let value = if random.chance(30) { "true" } else { "false" };
    format!("Done: {value}\n")
}

fn link(random: &mut Random) -> Option<String> {
    random.chance(50).then(|| {
        let path = words::block_id(random);
        let number = random.between(1..=9999);
        format!("Link: https://example.com/{path}/{number}\n")
    })
}

/// Returns text for 6 rows in 10, and an empty value for some other rows.
fn notes(random: &mut Random) -> Option<String> {
    if random.chance(60) {
        Some(format!("Notes: {}\n", words::words(random, 1..=12)))
    } else if random.chance(20) {
        Some(String::from("Notes:\n"))
    } else {
        None
    }
}

/// Returns links to 1–2 other rows, for 1 row in 4.
fn blocked_by(random: &mut Random, titles: &[String]) -> Option<String> {
    if !random.chance(25) {
        return None;
    }
    let count = random.between(1..=2);
    let lines: String = (0..count)
        .map(|_| format!("  - \"[[{}]]\"\n", random.pick(titles)))
        .collect();
    Some(format!("Blocked by:\n{lines}"))
}
