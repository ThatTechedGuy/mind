//! Speed test of quick find: a search of the 50,000 titles of the generated vault.
//!
//! The limit of task 1.8 is 50 ms for one search.

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;

use criterion::{Criterion, criterion_group, criterion_main};
use mind_core::find::{PageTitle, TitleIndex};
use mind_testkit::Seed;
use mind_testkit::vault::{self, PageCount};

/// The queries: one term, a typo, two terms, and three terms that no title has together.
const QUERIES: &[&str] = &["plan", "meetnig", "weekly budget", "garden recipe thesis"];

/// The number of hits that the quick find window shows.
const RESULT_LIMIT: usize = 50;

/// Writes the vault of the speed tests and returns the title and the path of each page.
fn read_vault_titles() -> Vec<PageTitle> {
    let root = std::env::temp_dir().join(format!("mind-core-find-bench-{}", std::process::id()));
    let files = vault::write_vault(&root, PageCount::SPEED_TEST, Seed::new(1))
        .expect("the bench can write the vault in the temp folder");
    // The search needs only the paths, thus the files have no more use.
    let _ = fs::remove_dir_all(&root);
    files
        .into_iter()
        .map(|path: PathBuf| {
            let title = path
                .file_stem()
                .expect("each page file has a name")
                .to_string_lossy()
                .into_owned();
            PageTitle::new(title, path)
        })
        .collect()
}

fn search_titles(criterion: &mut Criterion) {
    let index = TitleIndex::new(read_vault_titles());
    for query in QUERIES {
        criterion.bench_function(
            &format!("search 50,000 titles for \"{query}\""),
            |bencher| {
                bencher.iter(|| index.search(black_box(query), RESULT_LIMIT));
            },
        );
    }
}

criterion_group!(benches, search_titles);
criterion_main!(benches);
