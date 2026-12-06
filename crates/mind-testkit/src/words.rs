//! Random words, and the titles, block IDs, and dates that the generators make from them.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::random::RandomSource;

/// The words of all generated text.
///
/// Some words have letters outside ASCII. The tests of file names and of search need them.
const WORDS: &[&str] = &[
    "plan",
    "project",
    "meeting",
    "notes",
    "idea",
    "draft",
    "review",
    "budget",
    "travel",
    "garden",
    "recipe",
    "book",
    "reading",
    "list",
    "weekly",
    "daily",
    "journal",
    "goal",
    "habit",
    "health",
    "design",
    "system",
    "editor",
    "block",
    "page",
    "vault",
    "sync",
    "search",
    "index",
    "link",
    "client",
    "server",
    "release",
    "bug",
    "fix",
    "feature",
    "test",
    "speed",
    "frame",
    "layout",
    "colour",
    "theme",
    "font",
    "table",
    "board",
    "view",
    "filter",
    "sort",
    "group",
    "query",
    "home",
    "work",
    "family",
    "friend",
    "school",
    "course",
    "lesson",
    "exam",
    "paper",
    "thesis",
    "music",
    "film",
    "game",
    "sport",
    "run",
    "walk",
    "swim",
    "bike",
    "trip",
    "hotel",
    "flight",
    "coffee",
    "tea",
    "bread",
    "soup",
    "salad",
    "dinner",
    "lunch",
    "market",
    "shop",
    "money",
    "tax",
    "invoice",
    "contract",
    "lease",
    "car",
    "house",
    "kitchen",
    "room",
    "desk",
    "lamp",
    "river",
    "mountain",
    "forest",
    "ocean",
    "island",
    "city",
    "village",
    "road",
    "bridge",
    "north",
    "south",
    "east",
    "west",
    "spring",
    "summer",
    "autumn",
    "winter",
    "morning",
    "night",
    "red",
    "green",
    "blue",
    "yellow",
    "orange",
    "brown",
    "gray",
    "quick",
    "slow",
    "small",
    "large",
    "new",
    "old",
    "first",
    "last",
    "open",
    "closed",
    "simple",
    "hard",
    "soft",
    "alpha",
    "beta",
    "gamma",
    "delta",
    "omega",
    "rust",
    "swift",
    "kernel",
    "agent",
    "model",
    "café",
    "über",
    "naïve",
    "résumé",
    "smörgås",
    "日記",
    "東京",
    "Москва",
    "λόγος",
    "😀",
];

/// Returns one word.
pub(crate) fn random_word(random: &mut RandomSource) -> &'static str {
    random.pick_one(WORDS)
}

/// Returns words with one space between them, with a word count in `count`.
pub(crate) fn random_words(random: &mut RandomSource, count: RangeInclusive<usize>) -> String {
    let count = random.number_in(count);
    let words: Vec<&str> = (0..count).map(|_| random_word(random)).collect();
    words.join(" ")
}

/// Returns the text with an upper-case first letter.
pub(crate) fn capitalize_first_letter(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// Returns 1–4 words with an upper-case first letter.
pub(crate) fn random_title(random: &mut RandomSource) -> String {
    capitalize_first_letter(&random_words(random, 1..=4))
}

/// Gives titles that are unique when the file system ignores case.
#[derive(Debug, Default)]
pub(crate) struct UniqueTitles {
    lower_case_titles: HashSet<String>,
}

impl UniqueTitles {
    /// Prevents a title.
    ///
    /// Use it for the name of a folder that is not a page.
    pub(crate) fn reserve_title(&mut self, title: &str) {
        self.lower_case_titles.insert(title.to_lowercase());
    }

    /// Returns a random title that no earlier call returned.
    ///
    /// If the words are taken, the title gets a number: "Plan 2".
    pub(crate) fn random_unique_title(&mut self, random: &mut RandomSource) -> String {
        let base = random_title(random);
        let mut candidate = base.clone();
        let mut number = 2;
        while !self.lower_case_titles.insert(candidate.to_lowercase()) {
            candidate = format!("{base} {number}");
            number += 1;
        }
        candidate
    }
}

/// Returns 6 lower-case letters and digits.
///
/// The generators use the value for a block ID (`^id`) and for a footnote label.
pub(crate) fn random_block_id(random: &mut RandomSource) -> String {
    const BLOCK_ID_CHARACTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    (0..6)
        .map(|_| char::from(*random.pick_one(BLOCK_ID_CHARACTERS)))
        .collect()
}

/// Returns a date from 2024 to 2027 in the form `YYYY-MM-DD`.
///
/// The day is 28 or less, thus each date is valid.
pub(crate) fn random_date(random: &mut RandomSource) -> String {
    let year = random.number_in(2024..=2027);
    let month = random.number_in(1..=12);
    let day = random.number_in(1..=28);
    format!("{year}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Seed;

    #[test]
    fn titles_are_unique_without_case() {
        let mut random = RandomSource::new(Seed::new(3));
        let mut titles = UniqueTitles::default();
        titles.reserve_title("Tasks");
        let mut seen = HashSet::new();
        for _ in 0..5000 {
            let title = titles.random_unique_title(&mut random);
            assert!(seen.insert(title.to_lowercase()), "{title} is not unique");
            assert_ne!(title.to_lowercase(), "tasks");
        }
    }
}
