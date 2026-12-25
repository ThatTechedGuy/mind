//! What: This file is responsible for the tests of the merge of two texts of one block.
//! Why: a wrong merge loses a typed word, makes a new word of two halves, or shows a kept word two times.
//! How: fixed cases of both sides at one place, and random words that a test can find again.

use super::{merge, tests::Random};
use crate::{Block, BlockId, Document};

/// Both sides change the same word, or write at the same place. The block has both texts as whole
/// words. A text that the other side has already does not come two times, and a word that both sides
/// kept next to their new text comes one time.
#[test]
fn two_changes_of_one_word_both_stay() {
    let id = BlockId::new();
    let page = |text: &str| Document::new(vec![Block::new(id, text.to_owned())]);
    for (base, mine, theirs, want) in [
        ("a cat sat", "a cart sat", "a cast sat", "a cart cast sat"),
        ("notebook", "Notebook", "notebooks", "Notebook notebooks"),
        ("buy", "buy milk", "buy bread", "buy milk bread"),
        ("", "milk", "bread", "milk bread"),
        ("to", "to do now", "to do", "to do now"),
        ("one two", "one", "one two three", "one two three"),
        (
            "The Overstory",
            "The Overstory a novel",
            "The Overstory by Powers",
            "The Overstory a novel by Powers",
        ),
        (
            "The Overstory",
            "The Overstory by Powers",
            "The Overstory a novel",
            "The Overstory by Powers a novel",
        ),
        // In the middle of a line, the new text is before the next word, which also comes one time.
        (
            "The Overstory is good",
            "The Overstory a novel is good",
            "The Overstory by Powers is good",
            "The Overstory a novel by Powers is good",
        ),
        ("Powers", "Richard Powers", "R. Powers", "Richard R. Powers"),
        // Text that starts with punctuation is after the word.
        (
            "The Overstory",
            "The Overstory, a novel",
            "The Overstory by Powers",
            "The Overstory, a novel by Powers",
        ),
        (
            "The Overstory",
            "The Overstory by Powers",
            "The Overstory, a novel",
            "The Overstory, a novel by Powers",
        ),
        (
            "The Overstory",
            "The Overstory,",
            "The Overstory.",
            "The Overstory, .",
        ),
        // Both sides changed the word itself.
        (
            "a cat",
            "a cats and dogs",
            "a cat sat",
            "a cats and dogs cat sat",
        ),
        ("a cat", "a category", "a cat food", "a category cat food"),
        // The word is two times in the saved text, or a side typed it again: each of these stays.
        (
            "buy buy",
            "buy buy milk",
            "buy buy bread",
            "buy buy milk bread",
        ),
        (
            "The Overstory",
            "The Overstory Overstory",
            "The Overstory by Powers",
            "The Overstory Overstory by Powers",
        ),
        (
            "Tea",
            "Tea\tat five",
            "Tea\u{a0}with Sam",
            "Tea\tat five\u{a0}with Sam",
        ),
        ("Café", "Café au lait", "Café noir", "Café au lait noir"),
        ("naïve", "naïves", "naïver", "naïves naïver"),
        // One side joins two words: the new word stays whole.
        (
            "note book",
            "notebook",
            "note new book",
            "notebook note new book",
        ),
        (
            "note book",
            "note new book",
            "notebook",
            "note new book notebook",
        ),
        // One side writes before the word, and the other side writes punctuation after it.
        (
            "Overstory",
            "Overstory, a novel",
            "The Overstory",
            "The Overstory, a novel",
        ),
        ("buy", "buy, milk", "buy, bread", "buy, milk, bread"),
        ("日本", "日本 語", "日本 人", "日本 語 人"),
    ] {
        let merged = merge(&page(base), &page(mine), &page(theirs));
        assert_eq!(
            merged.blocks()[0].text(),
            want,
            "{base:?} {mine:?} {theirs:?}"
        );
    }
}

/// 20,000 random pairs of changes to a line of words, some of them two times. Each side writes one or two
/// words, as whole words, after a word with a space, a tab, or punctuation, or as a longer word. A side can
/// also remove a word. Each new word of both sides is in the merge, and the merge has no other new word.
/// When each side writes at one place and removes no word, no old word comes more times than in either side.
#[test]
fn a_merge_keeps_each_new_word_and_no_old_word_twice() {
    let mut random = Random(11);
    let old = ["é0", "word", "w2", "word", "ünd", "w5"];
    let spaces = [" ", "\t", ", ", ". "];
    for round in 0..20_000 {
        let base: Vec<&str> = old[..random.below(old.len() + 1)].to_vec();
        let mut side = |name: &str| {
            let mut words: Vec<String> = base.iter().map(|word| word.to_string()).collect();
            // One or two words at one place, or two words at two places.
            let places = 1 + random.below(2);
            let mut removes = false;
            for place in 0..places {
                let count = if places == 1 { 1 + random.below(2) } else { 1 };
                let new: Vec<String> = (0..count)
                    .map(|n| format!("{name}{round}x{place}y{n}"))
                    .collect();
                let new = new.join(" ");
                let at = random.below(words.len() + 1);
                match (random.below(6), at.checked_sub(1)) {
                    (0, Some(before)) => {
                        let space = spaces[random.below(spaces.len())];
                        words[before] = format!("{}{space}{new}", words[before]);
                    }
                    // A change of the word itself, or a removed word.
                    (1, Some(before)) => words[before] = format!("{}{new}", words[before]),
                    // Two words become one.
                    (3, Some(before)) if before + 1 < words.len() => {
                        let next = words.remove(before + 1);
                        words[before].push_str(&next);
                        words.insert(at.min(words.len()), new);
                        removes = true;
                    }
                    (2, Some(before)) => {
                        words.remove(before);
                        removes = true;
                    }
                    _ => words.insert(at, new),
                }
            }
            (words.join(" "), places == 1 && !removes)
        };
        let ((mine, my_place), (theirs, their_place)) = (side("m"), side("t"));
        let base = base.join(" ");
        let id = BlockId::new();
        let page = |text: &str| Document::new(vec![Block::new(id, text.to_owned())]);
        let merged = merge(&page(&base), &page(&mine), &page(&theirs));
        let text = merged.blocks()[0].text();
        let words = |text: &str| -> Vec<String> {
            let words = text.split(|letter: char| !letter.is_alphanumeric());
            words
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let (got, of_mine, of_theirs) = (words(text), words(&mine), words(&theirs));
        let count = |words: &[String], word: &str| words.iter().filter(|own| *own == word).count();
        // No two halves make a new word.
        for word in &got {
            assert!(
                of_mine.contains(word) || of_theirs.contains(word),
                "{word} is new: {base:?} {mine:?} {theirs:?} {text:?}"
            );
        }
        for word in of_mine.iter().chain(&of_theirs) {
            let most = count(&of_mine, word).max(count(&of_theirs, word));
            if old.contains(&word.as_str()) {
                if !(my_place && their_place) {
                    continue;
                }
                assert!(
                    count(&got, word) <= most,
                    "{word} twice: {base:?} {mine:?} {theirs:?} {text:?}"
                );
            } else {
                // A side can have a longer word with the word of the other side, as after two saves of one typed
                // word. The longer word stays.
                let longer = got.iter().any(|own| own.starts_with(word.as_str()));
                assert!(longer, "{word} went: {base:?} {mine:?} {theirs:?} {text:?}");
            }
        }
    }
}

/// Both sides write new words next to the same words. Each new word stays whole: no two new words become one.
#[test]
fn new_words_at_one_place_stay_whole() {
    let id = BlockId::new();
    let page = |text: &str| Document::new(vec![Block::new(id, text.into())]);
    let cases = [
        ("w15 w16", "w112 w15 w82 w16 w96", "w15 w168 w16"),
        ("tea at four", "green tea at four", "tea at fourteen"),
        ("cat", "cart", "cast"),
    ];
    for (base, mine, theirs) in cases {
        for merged in [
            merge(&page(base), &page(mine), &page(theirs)),
            merge(&page(base), &page(theirs), &page(mine)),
        ] {
            let text = merged.blocks()[0].text();
            let words: Vec<&str> = text.split_whitespace().collect();
            let new = mine.split_whitespace().chain(theirs.split_whitespace());
            for word in new.filter(|word| !base.split_whitespace().any(|old| old == *word)) {
                assert!(words.contains(&word), "{word} in {text:?}");
            }
        }
    }
}
