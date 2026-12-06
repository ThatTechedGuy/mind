//! One line of text with the inline marks of PRD E5, in the Markdown forms of tech plan section 2.

use crate::random::Random;
use crate::words;

/// The colour names of design standard section 1.4, without `default`.
const COLOURS: &[&str] = &["gray", "brown", "orange", "yellow", "green", "blue", "red"];

/// The marks that a group of words can get.
#[derive(Debug, Clone, Copy)]
enum Mark {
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

const MARKS: &[Mark] = &[
    Mark::Bold,
    Mark::Italic,
    Mark::BoldItalic,
    Mark::Underline,
    Mark::Code,
    Mark::Strikethrough,
    Mark::Highlight,
    Mark::Link,
    Mark::PageLink,
    Mark::TextColour,
    Mark::HighlightColour,
];

/// Returns 4–24 words that end with a full stop. About one group of words in three has a mark.
///
/// `pages` gives the titles for `[[...]]` links. If it is empty, the line has no page links.
pub(crate) fn line(random: &mut Random, pages: &[String]) -> String {
    let total = random.between(4..=24);
    let mut groups = Vec::new();
    let mut used = 0;
    while used < total {
        let size = random.between(1..=3).min(total - used);
        let text = words::words(random, size..=size);
        let group = if used == 0 {
            words::capitalize(&text)
        } else if random.chance(35) {
            marked(random, &text, pages)
        } else {
            text
        };
        groups.push(group);
        used += size;
    }
    groups.join(" ") + "."
}

/// Returns the text with one random mark.
fn marked(random: &mut Random, text: &str, pages: &[String]) -> String {
    match *random.pick(MARKS) {
        Mark::Bold => format!("**{text}**"),
        Mark::Italic => format!("*{text}*"),
        Mark::BoldItalic => format!("***{text}***"),
        Mark::Underline => format!("<u>{text}</u>"),
        Mark::Code => format!("`{text}`"),
        Mark::Strikethrough => format!("~~{text}~~"),
        Mark::Highlight => format!("=={text}=="),
        Mark::Link => format!("[{text}](https://example.com/{})", random.between(1..=9999)),
        Mark::PageLink if pages.is_empty() => text.to_owned(),
        Mark::PageLink => format!("[[{}]]", random.pick(pages)),
        Mark::TextColour => format!(
            "<span data-color=\"{}\">{text}</span>",
            random.pick(COLOURS)
        ),
        Mark::HighlightColour => format!(
            "<mark data-color=\"{}\">{text}</mark>",
            random.pick(COLOURS)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random::Seed;

    #[test]
    fn line_has_no_line_break_and_ends_with_a_full_stop() {
        let mut random = Random::new(Seed::new(4));
        let pages = vec![String::from("Some page")];
        for _ in 0..500 {
            let line = line(&mut random, &pages);
            assert!(!line.contains('\n'));
            assert!(line.ends_with('.'));
        }
    }
}
