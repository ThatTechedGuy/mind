//! The reader of `index.db`: full-text search, the list of pages, and the backlinks.

use std::ops::Range;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::contract::local_database_error::LocalDatabaseError;
use crate::contract::paths::PagePath;
use crate::contract::vault_index::{Backlink, IndexedPages, PageTextMatch, PageTextSearch};
use crate::index::index_database_error;

/// The text before each match in a snippet. It is a private-use character, which page text
/// almost never has.
const MATCH_START_MARKER: char = '\u{E000}';
/// The text after each match in a snippet.
const MATCH_END_MARKER: char = '\u{E001}';
/// The maximum number of words in a snippet. Thus the snippet fits on one line of the results.
const SNIPPET_WORD_LIMIT: i64 = 16;
/// The rank of a search. A word in the title has the weight of 10 words in the body, because
/// the user often searches for a page by its title.
const SEARCH_RANK_FUNCTION: &str = "bm25(10.0, 1.0)";

/// Reads `index.db` for search, quick find, and backlinks.
///
/// Open one reader for each thread that reads. A reader does not wait for the writer.
pub struct IndexReader {
    connection: Connection,
}

impl IndexReader {
    /// Opens `index_database_file` to read it.
    ///
    /// Open it after [`IndexWriter::open`], because the writer makes the file.
    ///
    /// [`IndexWriter::open`]: crate::index::writer::IndexWriter::open
    ///
    /// # Errors
    ///
    /// Returns an error if the file is not there or SQLite cannot open it.
    pub fn open(index_database_file: &Path) -> Result<Self, LocalDatabaseError> {
        let connection = Connection::open_with_flags(
            index_database_file,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(index_database_error)?;
        Ok(Self { connection })
    }

    fn search_index(
        &self,
        query: &str,
        result_limit: usize,
    ) -> rusqlite::Result<Vec<PageTextMatch>> {
        let Some(full_text_query) = make_full_text_query(query) else {
            return Ok(Vec::new());
        };
        // One query gives the snippets. A second query for each snippet is three times slower,
        // because FTS5 then evaluates the full match again for each result.
        let mut statement = self.connection.prepare_cached(
            "SELECT pages.page_path, matches.snippet
             FROM (
                 SELECT rowid, rank, snippet(page_search, 1, ?3, ?4, '…', ?5) AS snippet
                 FROM page_search
                 WHERE page_search MATCH ?1 AND rank MATCH ?6
                 ORDER BY rank
                 LIMIT ?2
             ) AS matches
             JOIN pages ON pages.page_id = matches.rowid
             ORDER BY matches.rank",
        )?;
        let rows = statement.query_map(
            (
                full_text_query,
                i64::try_from(result_limit).unwrap_or(i64::MAX),
                MATCH_START_MARKER.to_string(),
                MATCH_END_MARKER.to_string(),
                SNIPPET_WORD_LIMIT,
                SEARCH_RANK_FUNCTION,
            ),
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )?;
        let mut text_matches = Vec::new();
        for row in rows {
            let (page_path, marked_snippet) = row?;
            let Ok(page) = PagePath::new(&page_path) else {
                continue;
            };
            let (snippet, matched_byte_ranges) = remove_match_markers(&marked_snippet);
            text_matches.push(PageTextMatch::new(page, snippet, matched_byte_ranges));
        }
        Ok(text_matches)
    }

    fn list_pages(&self) -> rusqlite::Result<Vec<PagePath>> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT page_path FROM pages ORDER BY page_path")?;
        let page_paths = statement.query_map([], |row| row.get::<_, String>(0))?;
        let mut pages = Vec::new();
        for page_path in page_paths {
            if let Ok(page) = PagePath::new(&page_path?) {
                pages.push(page);
            }
        }
        Ok(pages)
    }

    fn list_links_to(&self, page: &PagePath) -> rusqlite::Result<Vec<Backlink>> {
        let targets = list_link_targets(page);
        let target_parameters = vec!["?"; targets.len()].join(", ");
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT source.page_path, links.link_context
             FROM page_links AS links
             JOIN pages AS source ON source.page_id = links.source_page_id
             WHERE links.link_target IN ({target_parameters}) AND source.page_path <> ?
             ORDER BY source.page_path, links.link_position"
        ))?;
        let parameters = targets.into_iter().chain([page.as_str().to_owned()]);
        let rows = statement.query_map(rusqlite::params_from_iter(parameters), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut backlinks = Vec::new();
        for row in rows {
            let (source_path, link_context) = row?;
            if let Ok(source_page) = PagePath::new(&source_path) {
                backlinks.push(Backlink::new(source_page, link_context));
            }
        }
        Ok(backlinks)
    }
}

impl PageTextSearch for IndexReader {
    fn search_page_text(
        &self,
        query: &str,
        result_limit: usize,
    ) -> Result<Vec<PageTextMatch>, LocalDatabaseError> {
        self.search_index(query, result_limit)
            .map_err(index_database_error)
    }
}

impl IndexedPages for IndexReader {
    fn list_indexed_pages(&self) -> Result<Vec<PagePath>, LocalDatabaseError> {
        self.list_pages().map_err(index_database_error)
    }

    fn list_backlinks(&self, page: &PagePath) -> Result<Vec<Backlink>, LocalDatabaseError> {
        self.list_links_to(page).map_err(index_database_error)
    }
}

/// Returns the FTS5 query for the words that the user typed, or `None` if it has no word.
///
/// Each word is an FTS5 string in double quotes. Thus `AND`, `-`, `:`, and `"` in the text of
/// the user are words, not operators. A word with no letter and no digit gives no token, thus
/// the function ignores it. The last word gets `*`, because the user can still type it.
fn make_full_text_query(query: &str) -> Option<String> {
    let words: Vec<&str> = query
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .collect();
    let (last_word, other_words) = words.split_last()?;
    let quote = |word: &str| format!("\"{}\"", word.replace('"', "\"\""));
    let mut strings: Vec<String> = other_words.iter().map(|word| quote(word)).collect();
    strings.push(format!("{}*", quote(last_word)));
    Some(strings.join(" "))
}

/// Returns the snippet without the match markers, and the byte range of each match in it.
fn remove_match_markers(marked_snippet: &str) -> (String, Vec<Range<usize>>) {
    let mut snippet = String::with_capacity(marked_snippet.len());
    let mut matched_byte_ranges = Vec::new();
    let mut match_start = None;
    for character in marked_snippet.chars() {
        match character {
            MATCH_START_MARKER => match_start = Some(snippet.len()),
            MATCH_END_MARKER => {
                if let Some(start) = match_start.take() {
                    matched_byte_ranges.push(start..snippet.len());
                }
            }
            _ => snippet.push(character),
        }
    }
    (snippet, matched_byte_ranges)
}

/// Returns each link target that can point to the page: its title, and its path without
/// `.md` with each number of parent folders.
///
/// For `Projects/Mind/Plan.md` the targets are `Plan`, `Mind/Plan`, and `Projects/Mind/Plan`.
fn list_link_targets(page: &PagePath) -> Vec<String> {
    let path_without_ending = page.child_folder();
    let path = path_without_ending.as_str();
    let mut targets = vec![path.to_owned()];
    for (slash_position, _) in path.match_indices('/') {
        targets.push(path[slash_position + 1..].to_owned());
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::timestamp::Timestamp;
    use crate::contract::vault_index::VaultIndexWriter;
    use crate::index::test_page_readers::{LinePageParser, TemporaryFolder};
    use crate::index::writer::IndexWriter;
    use crate::props::LosslessPropertiesEditor;

    /// Writes the pages into a new index and opens a reader for it.
    fn make_index(folder: &TemporaryFolder, pages: &[(&str, &str)]) -> (IndexWriter, IndexReader) {
        let index_database_file = folder.path().join("index.db");
        let mut writer = IndexWriter::open(
            &index_database_file,
            folder.path().join("vault"),
            Box::new(LinePageParser),
            Box::new(LosslessPropertiesEditor),
        )
        .unwrap();
        for (page_path, page_text) in pages {
            writer
                .index_page(
                    &PagePath::new(page_path).unwrap(),
                    page_text,
                    Timestamp::from_unix_milliseconds(0),
                )
                .unwrap();
        }
        (writer, IndexReader::open(&index_database_file).unwrap())
    }

    fn search_pages(reader: &IndexReader, query: &str) -> Vec<String> {
        reader
            .search_page_text(query, 10)
            .unwrap()
            .iter()
            .map(|text_match| text_match.page().as_str().to_owned())
            .collect()
    }

    #[test]
    fn search_needs_all_words_and_completes_only_the_last_word() {
        let folder = TemporaryFolder::new("search-words");
        let (_writer, reader) = make_index(
            &folder,
            &[
                ("Garden.md", "Plant the tomatoes in spring\n"),
                ("Trip.md", "Book the train for spring\n"),
                ("Shop.md", "Buy tomato seeds\n"),
            ],
        );
        assert_eq!(search_pages(&reader, "spring tomatoes"), ["Garden.md"]);
        // `tom` is the last word, thus it is the start of `tomatoes` and of `tomato`.
        let mut pages = search_pages(&reader, "tom");
        pages.sort();
        assert_eq!(pages, ["Garden.md", "Shop.md"]);
        // `tomato` is not the last word, thus it does not match `tomatoes`.
        assert_eq!(search_pages(&reader, "tomato seeds"), ["Shop.md"]);
        assert_eq!(search_pages(&reader, "tomato spring"), Vec::<String>::new());
    }

    #[test]
    fn search_ignores_case_diacritics_and_query_syntax() {
        let folder = TemporaryFolder::new("search-syntax");
        let (_writer, reader) = make_index(
            &folder,
            &[("Café.md", "Meet in Zürich AND \"Bern\": NOT today\n")],
        );
        for query in [
            "ZURICH",
            "cafe",
            "AND",
            "NOT",
            "\"bern\":",
            "title:",
            "bern -",
        ] {
            let expected: &[&str] = if query == "title:" {
                &[]
            } else {
                &["Café.md"]
            };
            assert_eq!(search_pages(&reader, query), expected, "{query}");
        }
        for query in ["", "   ", "- * :", "\""] {
            assert!(search_pages(&reader, query).is_empty(), "{query}");
        }
    }

    #[test]
    fn title_match_comes_before_a_body_match() {
        let folder = TemporaryFolder::new("search-rank");
        let (_writer, reader) = make_index(
            &folder,
            &[
                ("Notes.md", "The budget for the budget of the budget\n"),
                ("Budget.md", "Numbers\n"),
            ],
        );
        assert_eq!(search_pages(&reader, "budget"), ["Budget.md", "Notes.md"]);
    }

    #[test]
    fn search_gives_at_most_the_limit() {
        let folder = TemporaryFolder::new("search-limit");
        let pages: Vec<(String, &str)> = (0..20)
            .map(|number| (format!("Page {number}.md"), "same words\n"))
            .collect();
        let pages: Vec<(&str, &str)> = pages
            .iter()
            .map(|(path, text)| (path.as_str(), *text))
            .collect();
        let (_writer, reader) = make_index(&folder, &pages);
        assert_eq!(reader.search_page_text("same", 7).unwrap().len(), 7);
    }

    #[test]
    fn snippet_ranges_point_to_the_matched_words() {
        let folder = TemporaryFolder::new("search-snippet");
        let (_writer, reader) = make_index(
            &folder,
            &[(
                "Plan.md",
                "Build the éditeur for Mind, then test the editor\n",
            )],
        );
        let text_matches = reader.search_page_text("edit", 10).unwrap();
        let text_match = &text_matches[0];
        let matched_words: Vec<&str> = text_match
            .matched_byte_ranges()
            .iter()
            .map(|byte_range| &text_match.snippet()[byte_range.clone()])
            .collect();
        assert_eq!(matched_words, ["éditeur", "editor"]);
        assert!(text_match.snippet().starts_with("Build the éditeur"));
    }

    #[test]
    fn backlinks_match_the_title_and_each_path_suffix() {
        let folder = TemporaryFolder::new("backlinks");
        let (_writer, reader) = make_index(
            &folder,
            &[
                ("Projects/Mind/Plan.md", "Links to [[Plan]] itself\n"),
                (
                    "Journal.md",
                    "Read [[Plan#Goals]] today\nAlso [[Mind/Plan|the plan]]\n",
                ),
                ("Archive/Old.md", "See [[Projects/Mind/Plan]]\n"),
                (
                    "Other.md",
                    "See [[Plans]] and [[Other/Plan]] and [[plan]]\n",
                ),
            ],
        );
        let backlinks: Vec<(String, String)> = reader
            .list_backlinks(&PagePath::new("Projects/Mind/Plan.md").unwrap())
            .unwrap()
            .into_iter()
            .map(|backlink| {
                (
                    backlink.source_page().as_str().to_owned(),
                    backlink.link_context().to_owned(),
                )
            })
            .collect();
        let backlink = |source: &str, context: &str| (source.to_owned(), context.to_owned());
        assert_eq!(
            backlinks,
            [
                backlink("Archive/Old.md", "See Projects/Mind/Plan"),
                backlink("Journal.md", "Read Plan#Goals today"),
                backlink("Journal.md", "Also the plan"),
            ]
        );
    }

    #[test]
    fn indexed_pages_are_in_path_order() {
        let folder = TemporaryFolder::new("indexed-pages");
        let (_writer, reader) = make_index(&folder, &[("b.md", ""), ("a/c.md", ""), ("a.md", "")]);
        let pages: Vec<String> = reader
            .list_indexed_pages()
            .unwrap()
            .iter()
            .map(|page| page.as_str().to_owned())
            .collect();
        assert_eq!(pages, ["a.md", "a/c.md", "b.md"]);
    }

    #[test]
    fn reader_sees_the_last_commit_of_the_writer() {
        let folder = TemporaryFolder::new("reader-commit");
        let (mut writer, reader) = make_index(&folder, &[("Plan.md", "first words\n")]);
        assert_eq!(search_pages(&reader, "first"), ["Plan.md"]);
        writer
            .index_page(
                &PagePath::new("Plan.md").unwrap(),
                "second words\n",
                Timestamp::from_unix_milliseconds(1),
            )
            .unwrap();
        assert!(search_pages(&reader, "first").is_empty());
        assert_eq!(search_pages(&reader, "second"), ["Plan.md"]);
    }

    #[test]
    fn open_fails_when_the_index_file_is_not_there() {
        let folder = TemporaryFolder::new("reader-missing");
        assert!(IndexReader::open(&folder.path().join("index.db")).is_err());
    }
}
