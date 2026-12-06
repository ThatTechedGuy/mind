//! The database data set: a folder with a `_db.yml` schema and one page for each row (PRD D1, D2).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::block_sequence::{self, LinkTargets};
use crate::random::{RandomSource, Seed};
use crate::words::{self, UniqueTitles};

/// The options of the `Status` select property, with their colours.
const STATUS_OPTIONS: &[(&str, &str)] = &[
    ("Not started", "gray"),
    ("In progress", "blue"),
    ("Blocked", "red"),
    ("Done", "green"),
];
/// The options of the `Tags` multi-select property, with their colours.
const TAG_OPTIONS: &[(&str, &str)] = &[
    ("work", "blue"),
    ("home", "green"),
    ("urgent", "red"),
    ("idea", "yellow"),
    ("later", "gray"),
    ("errand", "orange"),
    ("reading", "brown"),
];

/// The views of `_db.yml`: a table view and a board view, with filter, sort, and group.
const VIEWS_YAML: &str = "\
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
    /// The database of the filter speed test (build plan task 2.13) has 10,000 rows.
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

/// Writes a database of `rows` rows in the folder `dir`.
///
/// The function returns the row files, relative to `dir`.
/// `_db.yml` has one property of each type of PRD D2, and a table view and a board view.
/// The name of the database is the name of the folder.
/// Each row is one page with its values as YAML properties.
/// Some rows have no value for a property, and some rows have blocks.
/// The relation property links to other rows of the same database.
///
/// # Errors
///
/// Returns an error if the function cannot write a folder or a file.
pub fn write_database(dir: &Path, rows: RowCount, seed: Seed) -> io::Result<Vec<PathBuf>> {
    let mut random = RandomSource::new(seed);
    let mut titles = UniqueTitles::default();
    let row_titles: Vec<String> = (0..rows.get())
        .map(|_| titles.random_unique_title(&mut random))
        .collect();
    write_database_folder(dir, &row_titles, &[], &mut random)
}

/// Writes `_db.yml` and one row page for each title in `row_titles`.
///
/// The function returns the row files, relative to `dir`.
/// The `[[...]]` links in the blocks of the rows use `page_titles`.
pub(crate) fn write_database_folder(
    dir: &Path,
    row_titles: &[String],
    page_titles: &[String],
    random: &mut RandomSource,
) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir)?;
    let schema = format_schema_yaml(&database_name_from_folder(dir));
    fs::write(dir.join("_db.yml"), schema)?;
    write_row_files(dir, row_titles, page_titles, random)
}

/// Returns the name of the folder, or "Database" if the path has no folder name.
fn database_name_from_folder(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || String::from("Database"),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Writes one row page for each title and returns the row files, relative to `dir`.
fn write_row_files(
    dir: &Path,
    row_titles: &[String],
    page_titles: &[String],
    random: &mut RandomSource,
) -> io::Result<Vec<PathBuf>> {
    let targets = LinkTargets::new(page_titles, &[]);
    row_titles
        .iter()
        .map(|title| {
            let file = PathBuf::from(format!("{title}.md"));
            fs::write(
                dir.join(&file),
                random_row_markdown(random, row_titles, targets),
            )?;
            Ok(file)
        })
        .collect()
}

/// Returns the text of `_db.yml` for the database `name`.
fn format_schema_yaml(name: &str) -> String {
    let properties = [
        format_options_property_yaml("Status", "select", STATUS_OPTIONS),
        format_options_property_yaml("Tags", "multi-select", TAG_OPTIONS),
        String::from("  Estimate:\n    type: number\n"),
        String::from("  Due:\n    type: date\n"),
        String::from("  Done:\n    type: checkbox\n"),
        String::from("  Link:\n    type: url\n"),
        String::from("  Notes:\n    type: text\n"),
        format!("  Blocked by:\n    type: relation\n    database: {name}\n"),
    ];
    format!(
        "# The schema and the views of the {name} database.\nname: {name}\nproperties:\n{}{VIEWS_YAML}",
        properties.concat()
    )
}

/// Returns a select property or a multi-select property with its options and their colours.
fn format_options_property_yaml(
    name: &str,
    property_type: &str,
    options: &[(&str, &str)],
) -> String {
    let mut yaml = format!("  {name}:\n    type: {property_type}\n    options:\n");
    for (option, colour) in options {
        yaml.push_str(&format!(
            "      - name: {option}\n        color: {colour}\n"
        ));
    }
    yaml
}

/// Returns the text of one row page.
///
/// The page has its YAML properties. Four rows in 10 also have 1–6 blocks.
fn random_row_markdown(
    random: &mut RandomSource,
    row_titles: &[String],
    targets: LinkTargets<'_>,
) -> String {
    let properties: String = [
        random_status_line(random),
        random_tags_lines(random),
        random_estimate_line(random),
        random_due_line(random),
        Some(random_done_line(random)),
        random_link_line(random),
        random_notes_line(random),
        random_blocked_by_lines(random, row_titles),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut markdown = format!("---\n{properties}---\n");
    if random.succeeds_in_percent(40) {
        let count = random.number_in(1..=6);
        let blocks = block_sequence::random_blocks_markdown(random, count, targets);
        markdown.push_str(&format!("\n{blocks}\n"));
    }
    markdown
}

/// Returns a status option for 95 rows in 100.
fn random_status_line(random: &mut RandomSource) -> Option<String> {
    random
        .succeeds_in_percent(95)
        .then(|| format!("Status: {}\n", random.pick_one(STATUS_OPTIONS).0))
}

/// Returns 1–3 tag options for 8 rows in 10.
///
/// A tag can occur two times, because the generator does not remove duplicates.
fn random_tags_lines(random: &mut RandomSource) -> Option<String> {
    if !random.succeeds_in_percent(80) {
        return None;
    }
    let count = random.number_in(1..=3);
    let lines: String = (0..count)
        .map(|_| format!("  - {}\n", random.pick_one(TAG_OPTIONS).0))
        .collect();
    Some(format!("Tags:\n{lines}"))
}

/// Returns a number from 0.0 to 40.0 with one decimal, for 85 rows in 100.
fn random_estimate_line(random: &mut RandomSource) -> Option<String> {
    // The number comes before the probability test. A change to this order changes the data
    // of each seed.
    let tenths = random.number_in(0..=400);
    random
        .succeeds_in_percent(85)
        .then(|| format!("Estimate: {}.{}\n", tenths / 10, tenths % 10))
}

/// Returns a due date for 9 rows in 10.
fn random_due_line(random: &mut RandomSource) -> Option<String> {
    random
        .succeeds_in_percent(90)
        .then(|| format!("Due: {}\n", words::random_date(random)))
}

/// Returns the checkbox value. Each row has it.
fn random_done_line(random: &mut RandomSource) -> String {
    let value = if random.succeeds_in_percent(30) {
        "true"
    } else {
        "false"
    };
    format!("Done: {value}\n")
}

/// Returns a URL for one row in 2.
fn random_link_line(random: &mut RandomSource) -> Option<String> {
    random.succeeds_in_percent(50).then(|| {
        let path = words::random_block_id(random);
        let number = random.number_in(1..=9999);
        format!("Link: https://example.com/{path}/{number}\n")
    })
}

/// Returns text for 6 rows in 10, and an empty value for some other rows.
fn random_notes_line(random: &mut RandomSource) -> Option<String> {
    if random.succeeds_in_percent(60) {
        Some(format!("Notes: {}\n", words::random_words(random, 1..=12)))
    } else if random.succeeds_in_percent(20) {
        Some(String::from("Notes:\n"))
    } else {
        None
    }
}

/// Returns links to 1–2 rows in `row_titles`, for one row in 4.
fn random_blocked_by_lines(random: &mut RandomSource, row_titles: &[String]) -> Option<String> {
    if !random.succeeds_in_percent(25) {
        return None;
    }
    let count = random.number_in(1..=2);
    let lines: String = (0..count)
        .map(|_| format!("  - \"[[{}]]\"\n", random.pick_one(row_titles)))
        .collect();
    Some(format!("Blocked by:\n{lines}"))
}
