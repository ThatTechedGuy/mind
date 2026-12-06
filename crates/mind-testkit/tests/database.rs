//! Tests of the database generator.

mod common;

use std::collections::HashSet;
use std::fs;
use std::time::Instant;

use common::TempDir;
use mind_testkit::Seed;
use mind_testkit::database::{self, RowCount};

#[test]
fn writes_the_full_database() {
    let dir = TempDir::new("database");
    let start = Instant::now();
    let rows = database::write_database(dir.path(), RowCount::SPEED_TEST, Seed::new(3)).unwrap();
    eprintln!(
        "database of {} rows in {:?}",
        RowCount::SPEED_TEST.get(),
        start.elapsed()
    );
    assert_eq!(rows.len(), RowCount::SPEED_TEST.get());

    let schema = fs::read_to_string(dir.path().join("_db.yml")).unwrap();
    for kind in [
        "type: text",
        "type: number",
        "type: select",
        "type: multi-select",
        "type: date",
        "type: checkbox",
        "type: url",
        "type: relation",
        "type: table",
        "type: board",
        "filter:",
        "sort:",
        "group:",
    ] {
        assert!(schema.contains(kind), "the schema has no {kind:?}");
    }

    let names: HashSet<String> = rows
        .iter()
        .map(|row| row.file_stem().unwrap().to_str().unwrap().to_lowercase())
        .collect();
    assert_eq!(names.len(), rows.len(), "two rows have the same name");
    let mut properties = HashSet::new();
    for row in &rows {
        let text = fs::read_to_string(dir.path().join(row)).unwrap();
        let yaml = text
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("---\n"))
            .unwrap()
            .0;
        for line in yaml.lines() {
            if let Some((key, _)) = line.split_once(':')
                && !line.starts_with(' ')
            {
                properties.insert(key.to_owned());
            }
            if let Some(target) = line
                .strip_prefix("  - \"[[")
                .and_then(|rest| rest.strip_suffix("]]\""))
            {
                assert!(names.contains(&target.to_lowercase()), "{target}");
            }
        }
    }
    let expected: HashSet<String> = [
        "Status",
        "Tags",
        "Estimate",
        "Due",
        "Done",
        "Link",
        "Notes",
        "Blocked by",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(properties, expected);
}

#[test]
fn same_seed_gives_same_files() {
    let first = TempDir::new("database-first");
    let second = TempDir::new("database-second");
    let third = TempDir::new("database-third");
    // The schema contains the name of the folder. Thus each database needs the same folder name.
    database::write_database(
        &first.path().join("Tasks"),
        RowCount::new(200),
        Seed::new(4),
    )
    .unwrap();
    database::write_database(
        &second.path().join("Tasks"),
        RowCount::new(200),
        Seed::new(4),
    )
    .unwrap();
    database::write_database(
        &third.path().join("Tasks"),
        RowCount::new(200),
        Seed::new(5),
    )
    .unwrap();
    let first = common::read_all_files_sorted(first.path());
    assert_eq!(first, common::read_all_files_sorted(second.path()));
    assert_ne!(first, common::read_all_files_sorted(third.path()));
}
