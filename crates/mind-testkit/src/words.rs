//! Random words, and the titles, block IDs, and dates that are made from them.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::random::Random;

/// Some words have letters outside ASCII, for the tests of file names and search.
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
pub(crate) fn word(random: &mut Random) -> &'static str {
    random.pick(WORDS)
}

/// Returns a number of words in `count`, separated by spaces.
pub(crate) fn words(random: &mut Random, count: RangeInclusive<usize>) -> String {
    let count = random.between(count);
    let list: Vec<&str> = (0..count).map(|_| word(random)).collect();
    list.join(" ")
}

/// Returns the text with an upper-case first letter.
pub(crate) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Returns 1–4 words with an upper-case first letter.
pub(crate) fn title(random: &mut Random) -> String {
    capitalize(&words(random, 1..=4))
}

/// Gives titles that are unique when the file system ignores case.
#[derive(Debug, Default)]
pub(crate) struct Titles {
    taken: HashSet<String>,
}

impl Titles {
    /// Prevents a title, for example the name of a folder that is not a page.
    pub(crate) fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_lowercase());
    }

    /// Returns a title that is not taken. If the words are taken, it adds a number: "Plan 2".
    pub(crate) fn next(&mut self, random: &mut Random) -> String {
        let base = title(random);
        let mut candidate = base.clone();
        let mut number = 2;
        while !self.taken.insert(candidate.to_lowercase()) {
            candidate = format!("{base} {number}");
            number += 1;
        }
        candidate
    }
}

/// Returns 6 lower-case letters and digits, for a block ID (`^id`) or a footnote label.
pub(crate) fn block_id(random: &mut Random) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    (0..6).map(|_| char::from(*random.pick(CHARS))).collect()
}

/// Returns a date from 2024 to 2027 as `YYYY-MM-DD`.
pub(crate) fn date(random: &mut Random) -> String {
    let year = random.between(2024..=2027);
    let month = random.between(1..=12);
    let day = random.between(1..=28);
    format!("{year}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Seed;

    #[test]
    fn titles_are_unique_without_case() {
        let mut random = Random::new(Seed::new(3));
        let mut titles = Titles::default();
        titles.reserve("Tasks");
        let mut seen = HashSet::new();
        for _ in 0..5000 {
            let title = titles.next(&mut random);
            assert!(seen.insert(title.to_lowercase()), "{title} is not unique");
            assert_ne!(title.to_lowercase(), "tasks");
        }
    }
}
