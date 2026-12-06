//! Lines of text with the inline marks of PRD E5, in the Markdown forms of tech plan section 2.

use crate::random::RandomSource;
use crate::words;

/// The colour names of design standard section 1.4, without `default`.
const CONTENT_COLOURS: &[&str] = &["gray", "brown", "orange", "yellow", "green", "blue", "red"];

/// An inline mark that a group of words can get.
#[derive(Debug, Clone, Copy)]
enum InlineMark {
    Bold,
    Italic,
    BoldItalic,
    Underline,
    Code,
    Strikethrough,
    Highlight,
    Link,
    PageLink,
    TextColour,
    HighlightColour,
}

/// Each inline mark, in the order that the random choice uses.
const INLINE_MARKS: &[InlineMark] = &[
    InlineMark::Bold,
    InlineMark::Italic,
    InlineMark::BoldItalic,
    InlineMark::Underline,
    InlineMark::Code,
    InlineMark::Strikethrough,
    InlineMark::Highlight,
    InlineMark::Link,
    InlineMark::PageLink,
    InlineMark::TextColour,
    InlineMark::HighlightColour,
];

/// Returns a line of 4–24 words that ends with a full stop.
///
/// Approximately one group of words in three has an inline mark.
/// The `[[...]]` links use the titles in `page_titles`.
/// If `page_titles` is empty, the line has no page links.
pub(crate) fn random_marked_line(random: &mut RandomSource, page_titles: &[String]) -> String {
    let word_total = random.number_in(4..=24);
    let mut word_groups = Vec::new();
    let mut words_used = 0;
    while words_used < word_total {
        let group_size = random.number_in(1..=3).min(word_total - words_used);
        let text = words::random_words(random, group_size..=group_size);
        let group = if words_used == 0 {
            words::capitalize_first_letter(&text)
        } else if random.succeeds_in_percent(35) {
            add_random_mark(random, &text, page_titles)
        } else {
            text
        };
        word_groups.push(group);
        words_used += group_size;
    }
    word_groups.join(" ") + "."
}

/// Returns the text with one random inline mark around it.
///
/// A page link replaces the text with the title of a page.
fn add_random_mark(random: &mut RandomSource, text: &str, page_titles: &[String]) -> String {
    match *random.pick_one(INLINE_MARKS) {
        InlineMark::Bold => format!("**{text}**"),
        InlineMark::Italic => format!("*{text}*"),
        InlineMark::BoldItalic => format!("***{text}***"),
        InlineMark::Underline => format!("<u>{text}</u>"),
        InlineMark::Code => format!("`{text}`"),
        InlineMark::Strikethrough => format!("~~{text}~~"),
        InlineMark::Highlight => format!("=={text}=="),
        InlineMark::Link => format!(
            "[{text}](https://example.com/{})",
            random.number_in(1..=9999)
        ),
        InlineMark::PageLink if page_titles.is_empty() => text.to_owned(),
        InlineMark::PageLink => format!("[[{}]]", random.pick_one(page_titles)),
        InlineMark::TextColour => format!(
            "<span data-color=\"{}\">{text}</span>",
            random.pick_one(CONTENT_COLOURS)
        ),
        InlineMark::HighlightColour => format!(
            "<mark data-color=\"{}\">{text}</mark>",
            random.pick_one(CONTENT_COLOURS)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Seed;

    #[test]
    fn line_has_no_line_break_and_ends_with_a_full_stop() {
        let mut random = RandomSource::new(Seed::new(4));
        let page_titles = vec![String::from("Some page")];
        for _ in 0..500 {
            let line = random_marked_line(&mut random, &page_titles);
            assert!(!line.contains('\n'));
            assert!(line.ends_with('.'));
        }
    }
}
