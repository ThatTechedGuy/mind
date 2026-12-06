//! Speed test of full-text search: a search of the 50,000 pages of the generated vault.
//!
//! The limit of task 1.7 is 50 ms for one search. The bench also measures one full rebuild.

use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};
use mind_core::contract::blocks::{Block, BlockContent, BlockKeySource};
use mind_core::contract::inlines::InlineText;
use mind_core::contract::page_markdown::{PageTextParser, ParsedPage};
use mind_core::contract::page_properties::{
    InvalidPropertiesYaml, PageProperty, PropertiesYamlEditor, PropertyName,
};
use mind_core::contract::page_sources::{BlockSourceRange, PageSource};
use mind_core::contract::pages::Page;
use mind_core::contract::vault_index::{PageTextSearch, VaultIndexWriter};
use mind_core::index::reader::IndexReader;
use mind_core::index::writer::IndexWriter;
use mind_testkit::Seed;
use mind_testkit::vault::{self, PageCount};

/// The queries: one word, a word that the user still types, two words, and three words that
/// few pages have together.
const QUERIES: &[&str] = &["plan", "mee", "weekly budget", "garden recipe thesis"];

/// The number of results that the search window shows.
const RESULT_LIMIT: usize = 50;

/// Reads the full page text as one text block, until the Markdown module of task 1.1 is on
/// `main`. The search speed depends on the number of words, not on the block types.
struct WholePageParser;

impl PageTextParser for WholePageParser {
    fn parse_page_text(&self, page_text: String, block_keys: &BlockKeySource) -> ParsedPage {
        let key = block_keys.make_block_key();
        let block = Block::new(
            key,
            BlockContent::Text(InlineText::from_plain_text(&page_text)),
        );
        let byte_range = 0..page_text.len();
        let source = PageSource::new(page_text, vec![BlockSourceRange::new(key, byte_range)])
            .expect("the range is the full text");
        ParsedPage::new(Page::new(None, vec![block]), source)
    }

    fn parse_changed_page_text(
        &self,
        page_text: String,
        _source_before: &PageSource,
        block_keys: &BlockKeySource,
    ) -> ParsedPage {
        self.parse_page_text(page_text, block_keys)
    }
}

/// Gives no properties, until the page properties module of task 1.2 is on `main`.
struct NoPropertiesEditor;

impl PropertiesYamlEditor for NoPropertiesEditor {
    fn read_page_properties(&self, _: &str) -> Result<Vec<PageProperty>, InvalidPropertiesYaml> {
        Ok(Vec::new())
    }

    fn replace_page_property(
        &self,
        properties_yaml: &str,
        _: &PageProperty,
    ) -> Result<String, InvalidPropertiesYaml> {
        Ok(properties_yaml.to_owned())
    }

    fn rename_page_property(
        &self,
        properties_yaml: &str,
        _: &PropertyName,
        _: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml> {
        Ok(properties_yaml.to_owned())
    }

    fn remove_page_property(
        &self,
        properties_yaml: &str,
        _: &PropertyName,
    ) -> Result<String, InvalidPropertiesYaml> {
        Ok(properties_yaml.to_owned())
    }
}

fn open_writer(index_database_file: &Path, vault_folder: PathBuf) -> IndexWriter {
    IndexWriter::open(
        index_database_file,
        vault_folder,
        Box::new(WholePageParser),
        Box::new(NoPropertiesEditor),
    )
    .expect("the bench can make the index in the temp folder")
}

fn search_page_text(criterion: &mut Criterion) {
    let root = std::env::temp_dir().join(format!("mind-core-index-bench-{}", std::process::id()));
    let vault_folder = root.join("vault");
    let index_database_file = root.join("index.db");
    vault::write_vault(&vault_folder, PageCount::SPEED_TEST, Seed::new(1))
        .expect("the bench can write the vault in the temp folder");

    let mut writer = open_writer(&index_database_file, vault_folder.clone());
    let rebuild_start = Instant::now();
    writer
        .update_index_from_vault()
        .expect("the bench can build the index");
    println!(
        "first build of the index of 50,000 pages: {:.2} s",
        rebuild_start.elapsed().as_secs_f64()
    );

    let reader = IndexReader::open(&index_database_file).expect("the index file is there");
    for query in QUERIES {
        criterion.bench_function(&format!("search 50,000 pages for \"{query}\""), |bencher| {
            bencher.iter(|| {
                reader
                    .search_page_text(black_box(query), RESULT_LIMIT)
                    .expect("the search works")
            });
        });
    }

    let mut rebuild_group = criterion.benchmark_group("rebuild");
    rebuild_group
        .sample_size(10)
        .measurement_time(Duration::from_secs(60));
    rebuild_group.bench_function("rebuild the index of 50,000 pages", |bencher| {
        bencher.iter(|| writer.rebuild_index().expect("the rebuild works"));
    });
    rebuild_group.finish();

    drop(reader);
    drop(writer);
    let _ = fs::remove_dir_all(&root);
}

criterion_group!(benches, search_page_text);
criterion_main!(benches);
