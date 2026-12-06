//! Quick find: the fuzzy search of page titles (feature N2).
//!
//! `frizbee` gives a score for each term of the query. This module multiplies each score by the
//! rank weight of tech plan section 1, adds the scores of the terms, and sorts the pages.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use frizbee::{Config, Matcher, Pattern, PatternConfig, SortStrategy};

/// A term with this number of characters or more can have one wrong character.
///
/// A shorter term with one typo matches almost each title, thus it gets no typo.
const MIN_TERM_LENGTH_FOR_TYPO: usize = 4;

/// When no page matches all terms, a page must match this percent of the terms.
const FALLBACK_TERM_PERCENT: usize = 60;

/// The title and the path of one page: the input of the search.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageTitle {
    title: String,
    /// The path is relative to the vault.
    path: PathBuf,
}

impl PageTitle {
    /// Makes a page title. The path must be relative to the vault.
    pub fn new(title: String, path: PathBuf) -> Self {
        Self { title, path }
    }

    /// Returns the title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the path, relative to the vault.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Compares two pages by title, then by path. Thus the order of equal scores is stable.
    fn cmp_title(&self, other: &Self) -> Ordering {
        self.title
            .cmp(&other.title)
            .then_with(|| self.path.cmp(&other.path))
    }
}

/// `frizbee` matches the query against the title.
impl AsRef<str> for PageTitle {
    fn as_ref(&self) -> &str {
        &self.title
    }
}

/// One page that the search found.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TitleHit {
    page: PageTitle,
    score: u32,
}

impl TitleHit {
    /// Returns the page.
    pub fn page(&self) -> &PageTitle {
        &self.page
    }

    /// Returns the rank of the page. A higher score is a better match.
    ///
    /// Compare scores only in the results of one search.
    pub fn score(&self) -> u32 {
        self.score
    }
}

/// The titles of all pages, ready for a search.
///
/// Make the index again when a page gets a new title or a new path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleIndex {
    pages: Vec<PageTitle>,
    /// The title of each page in lower case, in the order of `pages`.
    lower_case_titles: Vec<String>,
}

impl TitleIndex {
    /// Makes an index of the pages.
    pub fn new(pages: Vec<PageTitle>) -> Self {
        let lower_case_titles = pages.iter().map(|page| page.title.to_lowercase()).collect();
        Self {
            pages,
            lower_case_titles,
        }
    }

    /// Returns a maximum of `limit` pages that match `query`, the best match first.
    ///
    /// The whitespace in the query divides the terms. The function does not read operators such as
    /// `!` or `^`, because a title can contain them. A page must match all terms. If no page
    /// matches all terms, a page must match 60% of the terms. Pages with the same score are in
    /// the order of their titles.
    pub fn search(&self, query: &str, limit: usize) -> Vec<TitleHit> {
        let terms: Vec<&str> = query.split_whitespace().collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let mut tallies = vec![TermTally::default(); self.pages.len()];
        for term in &terms {
            self.add_term_scores(term, &mut tallies);
        }
        let required_terms = required_term_count(&tallies, terms.len());
        let mut ranked: Vec<(usize, u32)> = tallies
            .iter()
            .enumerate()
            .filter(|(_, tally)| tally.matched_terms >= required_terms)
            .map(|(index, tally)| (index, tally.weighted_score))
            .collect();
        ranked.sort_unstable_by(|(left_index, left_score), (right_index, right_score)| {
            right_score
                .cmp(left_score)
                .then_with(|| self.pages[*left_index].cmp_title(&self.pages[*right_index]))
        });
        ranked.truncate(limit);
        ranked
            .into_iter()
            .map(|(index, score)| TitleHit {
                page: self.pages[index].clone(),
                score,
            })
            .collect()
    }

    /// Adds the weighted score of one term to the tally of each page that matches the term.
    fn add_term_scores(&self, term: &str, tallies: &mut [TermTally]) {
        let lower_case_term = term.to_lowercase();
        let pattern =
            Pattern::new(term, PatternConfig::default()).max_typos(Some(typo_limit(term)));
        // The search sorts the pages after it adds all terms. Thus `frizbee` does not sort.
        let config = Config::default().sort(SortStrategy::IndexAsc);
        let mut matcher = Matcher::new(pattern, &config);
        for found in matcher.match_list(&self.pages) {
            let index = usize::try_from(found.index).expect("a u32 index fits in a usize");
            let position = TermPosition::find(&lower_case_term, &self.lower_case_titles[index]);
            let tally = &mut tallies[index];
            tally.matched_terms += 1;
            tally.weighted_score += u32::from(found.score) * position.weight_in_quarters();
        }
    }
}

/// The terms that one page matches, and the sum of their weighted scores.
#[derive(Debug, Clone, Copy, Default)]
struct TermTally {
    matched_terms: usize,
    weighted_score: u32,
}

/// The place in the title where a term occurs. It gives the rank weight of tech plan section 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TermPosition {
    /// The title starts with the term.
    TitlePrefix,
    /// A word after the first word starts with the term.
    WordPrefix,
    /// The term is in a word, or only a fuzzy match finds it.
    Elsewhere,
}

impl TermPosition {
    /// Finds the position of a term in a title. The two values must be in lower case.
    fn find(lower_case_term: &str, lower_case_title: &str) -> Self {
        if lower_case_title.starts_with(lower_case_term) {
            Self::TitlePrefix
        } else if has_word_with_prefix(lower_case_title, lower_case_term) {
            Self::WordPrefix
        } else {
            Self::Elsewhere
        }
    }

    /// Returns the rank weight in quarters: ×1.5, ×1.25, and ×1.
    ///
    /// Quarters keep the scores as integers. Thus the sort of equal scores is exact.
    fn weight_in_quarters(self) -> u32 {
        match self {
            Self::TitlePrefix => 6,
            Self::WordPrefix => 5,
            Self::Elsewhere => 4,
        }
    }
}

/// Returns true if a word after the first word of the title starts with the term.
///
/// A word starts after a character that is not a letter or a digit.
fn has_word_with_prefix(title: &str, term: &str) -> bool {
    let mut previous_is_alphanumeric = true;
    for (index, character) in title.char_indices() {
        if !previous_is_alphanumeric && title[index..].starts_with(term) {
            return true;
        }
        previous_is_alphanumeric = character.is_alphanumeric();
    }
    false
}

/// Returns the number of wrong characters that `frizbee` accepts in the term.
fn typo_limit(term: &str) -> u16 {
    if term.chars().count() >= MIN_TERM_LENGTH_FOR_TYPO {
        1
    } else {
        0
    }
}

/// Returns the number of terms that a page must match.
///
/// This is all terms if one page matches all terms. If not, it is 60% of the terms, rounded up.
fn required_term_count(tallies: &[TermTally], term_count: usize) -> usize {
    if tallies
        .iter()
        .any(|tally| tally.matched_terms == term_count)
    {
        term_count
    } else {
        (term_count * FALLBACK_TERM_PERCENT).div_ceil(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index_of(titles: &[&str]) -> TitleIndex {
        let pages = titles
            .iter()
            .map(|title| PageTitle::new(title.to_string(), PathBuf::from(format!("{title}.md"))))
            .collect();
        TitleIndex::new(pages)
    }

    fn found_titles(index: &TitleIndex, query: &str) -> Vec<String> {
        index
            .search(query, 100)
            .iter()
            .map(|hit| hit.page().title().to_string())
            .collect()
    }

    #[test]
    fn empty_query_finds_nothing() {
        let index = index_of(&["Plan"]);
        assert!(index.search("   ", 10).is_empty());
    }

    #[test]
    fn hit_gives_the_path_of_the_page() {
        let index = index_of(&["Budget"]);
        let hits = index.search("budget", 10);
        assert_eq!(hits[0].page().path(), Path::new("Budget.md"));
    }

    #[test]
    fn finds_a_title_when_one_letter_is_wrong() {
        let index = index_of(&["Meeting notes", "Garden"]);
        assert_eq!(found_titles(&index, "meating"), ["Meeting notes"]);
    }

    #[test]
    fn short_term_gets_no_typo() {
        let index = index_of(&["Bug list", "Big list"]);
        assert_eq!(found_titles(&index, "bug"), ["Bug list"]);
    }

    #[test]
    fn page_must_match_all_terms() {
        let index = index_of(&["Plan budget", "Plan trip", "Budget review"]);
        assert_eq!(found_titles(&index, "plan budget"), ["Plan budget"]);
    }

    #[test]
    fn sixty_percent_of_the_terms_must_match_when_no_page_matches_all() {
        let index = index_of(&["Garden plan", "Garden budget", "Garden", "Music"]);
        let mut titles = found_titles(&index, "garden plan budget");
        titles.sort();
        // No page matches 3 terms. Thus a page must match 2 terms.
        assert_eq!(titles, ["Garden budget", "Garden plan"]);
    }

    #[test]
    fn limit_keeps_the_best_hits() {
        let index = index_of(&["Notes", "Notes 2", "Notes 3"]);
        let hits = index.search("notes", 2);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].page().title(), "Notes");
    }

    #[test]
    fn equal_scores_are_in_title_order() {
        let index = index_of(&["Plan c", "Plan a", "Plan b"]);
        assert_eq!(found_titles(&index, "plan"), ["Plan a", "Plan b", "Plan c"]);
    }

    #[test]
    fn rank_weights_put_prefix_matches_before_fuzzy_matches() {
        // The raw frizbee scores are 75, 72, and 68. Thus frizbee alone puts "p-lan" first.
        let index = index_of(&["p-lan", "Weekly plan", "Planets"]);
        assert_eq!(
            found_titles(&index, "plan"),
            ["Planets", "Weekly plan", "p-lan"]
        );
    }

    #[test]
    fn term_position_gives_the_rank_weight() {
        assert_eq!(
            TermPosition::find("plan", "plan review"),
            TermPosition::TitlePrefix
        );
        assert_eq!(
            TermPosition::find("plan", "weekly plan"),
            TermPosition::WordPrefix
        );
        assert_eq!(
            TermPosition::find("plan", "airplane"),
            TermPosition::Elsewhere
        );
        assert_eq!(
            TermPosition::find("c++", "learn c++ now"),
            TermPosition::WordPrefix
        );
        assert_eq!(
            TermPosition::find("plan", "plnaer"),
            TermPosition::Elsewhere
        );
    }
}
