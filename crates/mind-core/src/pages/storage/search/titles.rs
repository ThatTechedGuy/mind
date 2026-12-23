//! What: This file is responsible for the match of a search text with the title of a page. It gives
//! the score of a title and the letters that match.
//! Why: a search examines each title at each key, thus the match must be fast. A title must match
//! the letters of an abbreviation ("mtg" for "Meeting notes") and a word with a typing error.
//! How: each word of the search text must match. A fuzzy matcher scores a word whose letters are in
//! the title in their order. A word of the title that is one typing error away gets the score of an
//! exact match with one letter less than the typed word. Thus "meetnig" puts "Meeting" above a
//! title that has its letters far apart, and "the" puts "The plan" above "Then". A title that is
//! equal to the search text comes first.

use std::{collections::HashMap, ops::Range};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::typed_words;
use crate::pages::rules::words::{is_near, letter, letters, words};

/// The most that one letter of an exact match gives in the matcher, and one more.
const LETTER: u32 = 27;

/// The score that a title equal to the search text gets more.
const EQUAL: u32 = 1 << 20;

/// One word of the search text.
struct Word {
    /// The letters of the word, for the near words.
    letters: Vec<char>,
    /// The fuzzy match of the word.
    fuzzy: Pattern,
    /// The near word of the title that the search examines now.
    near: Option<Range<usize>>,
}

/// The match of one search text with the titles.
pub(super) struct TitleSearch {
    text: String,
    words: Vec<Word>,
    matcher: Matcher,
    /// The match of each near word that a title had.
    near: HashMap<String, Pattern>,
    /// The memory that the matcher and the near words use again for each title.
    buffer: Vec<char>,
    word: Vec<char>,
}

impl TitleSearch {
    /// Makes the match of `text`, which has one word or more.
    pub fn new(text: &str) -> Self {
        // `prefer_prefix` ranks a title that starts with the text above one that has it in the
        // middle.
        let mut config = Config::DEFAULT;
        config.prefer_prefix = true;
        Self {
            text: text.to_lowercase(),
            words: typed_words(text)
                .map(|word| Word {
                    letters: letters(word).collect(),
                    fuzzy: pattern(word),
                    near: None,
                })
                .collect(),
            matcher: Matcher::new(config),
            near: HashMap::new(),
            buffer: Vec::new(),
            word: Vec::new(),
        }
    }

    /// The match of `title`: the score when each word of the text matches, or else the words that
    /// match, one bit for each word.
    pub fn score(&mut self, title: &str) -> Result<u32, u64> {
        self.find_near(title);
        let (mut total, mut found) = (0, 0_u64);
        for index in 0..self.words.len() {
            let near = self.words[index].near.clone();
            let near = near.map(|word| self.near_score(index, &title[word], title));
            let shown = Utf32Str::new(title, &mut self.buffer);
            let fuzzy = self.words[index].fuzzy.score(shown, &mut self.matcher);
            if let Some(score) = near.max(fuzzy) {
                total += score;
                found |= 1 << index;
            }
        }
        if found.count_ones() as usize != self.words.len() {
            return Err(found);
        }
        let equal = title.len() == self.text.len() && title.to_lowercase() == self.text;
        Ok(total + if equal { EQUAL } else { 0 })
    }

    /// The score of `word` of `title`, which is near to word `index` of the text.
    fn near_score(&mut self, index: usize, word: &str, title: &str) -> u32 {
        let typed = self.words[index].letters.len();
        // The letters that `word` has more than the typed word less one: 0, 1, or 2.
        let more = (word.chars().count() + 1).saturating_sub(typed);
        let pattern = match self.near.get(word) {
            Some(pattern) => pattern,
            None => self.near.entry(word.to_owned()).or_insert(pattern(word)),
        };
        let title = Utf32Str::new(title, &mut self.buffer);
        let score = pattern.score(title, &mut self.matcher).unwrap_or(0);
        score.saturating_sub(LETTER * more as u32)
    }

    /// Gives each word of the text the first word of `title` that is one typing error away.
    fn find_near(&mut self, title: &str) {
        for word in &mut self.words {
            word.near = None;
        }
        for range in words(title) {
            let word = &title[range.clone()];
            let ends = (word.chars().next(), word.chars().next_back());
            let ends = (ends.0.map(letter), ends.1.map(letter));
            self.word.clear();
            for typed in &mut self.words {
                // One error leaves the first letter or the last letter as it is, thus this skips
                // most of the words at once.
                if typed.near.is_some()
                    || (typed.letters.first() != ends.0.as_ref()
                        && typed.letters.last() != ends.1.as_ref())
                {
                    continue;
                }
                if self.word.is_empty() {
                    self.word.extend(letters(word));
                }
                if is_near(&typed.letters, &self.word) {
                    typed.near = Some(range.clone());
                }
            }
        }
    }

    /// The parts of `title`, which matches, that the words of the text match.
    pub fn highlights(&mut self, title: &str) -> Vec<Range<usize>> {
        self.find_near(title);
        let (mut indices, mut ranges) = (Vec::new(), Vec::new());
        for index in 0..self.words.len() {
            let near = self.words[index].near.clone();
            let near = near.map(|word| (self.near_score(index, &title[word.clone()], title), word));
            let shown = Utf32Str::new(title, &mut self.buffer);
            let before = indices.len();
            let word = &self.words[index].fuzzy;
            let fuzzy = word.indices(shown, &mut self.matcher, &mut indices);
            if let Some((score, word)) = near
                && Some(score) >= fuzzy
            {
                indices.truncate(before);
                ranges.push(word);
            }
        }
        ranges.extend(byte_ranges(title, &mut indices));
        join(ranges)
    }
}

/// The fuzzy match of `word`.
fn pattern(word: &str) -> Pattern {
    // Smart case: small letters match both cases, a capital letter matches only itself.
    // Smart normalization: "e" matches "é".
    Pattern::new(
        word,
        CaseMatching::Smart,
        Normalization::Smart,
        AtomKind::Fuzzy,
    )
}

/// Sorts `ranges`, and joins the ranges that meet.
pub(super) fn join(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_unstable_by_key(|range| range.start);
    ranges.dedup_by(|next, last| {
        let meet = next.start <= last.end;
        if meet {
            last.end = last.end.max(next.end);
        }
        meet
    });
    ranges
}

/// Turns the letter indices of a match into byte ranges of `title`. The matcher counts the
/// letters that a person sees (graphemes), thus "❤️" is one letter. Next indices join into one
/// range.
fn byte_ranges(title: &str, indices: &mut Vec<u32>) -> Vec<Range<usize>> {
    // Each word of the text gives its own indices, thus they can repeat and be out of order.
    indices.sort_unstable();
    indices.dedup();
    let mut wanted = indices.iter().copied().peekable();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (index, (start, letter)) in title.grapheme_indices(true).enumerate() {
        if wanted.peek() != Some(&(index as u32)) {
            continue;
        }
        wanted.next();
        let end = start + letter.len();
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::byte_ranges;

    #[test]
    fn byte_ranges_join_next_letters_and_count_bytes_of_wide_letters() {
        // "é" is 2 bytes, thus the last "f", character 5, is at byte 6.
        assert_eq!(byte_ranges("café f", &mut vec![5, 0, 1, 0]), [0..2, 6..7]);
        assert_eq!(byte_ranges("éa", &mut vec![0, 1]), vec![0..3]);
    }

    #[test]
    fn byte_ranges_count_an_emoji_with_a_modifier_as_one_letter() {
        // The matcher counts what a person sees: "❤️" is one letter, but two chars (the heart
        // and a variation selector) and 6 bytes. "Plan" is letters 2 to 5, at bytes 7 to 11.
        assert_eq!(byte_ranges("❤️ Plan", &mut vec![2, 3, 4, 5]), vec![7..11]);
    }
}
