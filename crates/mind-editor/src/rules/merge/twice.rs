//! What: This file is responsible for one word that both sides kept next to their new text. The merge keeps the
//! word one time.
//! Why: "The Overstory" to "The Overstory a novel" and "The Overstory by Powers" must give "The Overstory a novel by
//! Powers", not "The Overstory a novel Overstory by Powers". A word that a side changed, such as "cat" to "cats", is
//! not kept, thus both versions stay.
//! How: `kept_edges` finds the words that a side keeps around its change. `without_twice` removes the kept words
//! from one side when the other side has them next to its new text, where both texts meet.

use std::ops::Range;

use super::{change, difference};
use crate::Block;

/// A side of a merge: its block, its part as `parts` gives it, and the bytes of the saved text that it changed as
/// `kept_edges` gives them.
pub(super) type Side<'a> = (&'a Block, Range<usize>, Range<usize>);

/// For two changes that touch: the first side and the end of its text, then the second side and the start of its
/// text, when both sides added text next to a word that they kept, such as "buy" to "buy milk" and "buy bread". The
/// word then comes from one side only. `None` when no word comes twice. A word that a side changed, such as "cat" to
/// "cats", is not kept, thus both versions stay.
pub(super) fn without_twice<'a>(
    base: &str,
    mut sides: [Side<'a>; 2],
) -> Option<(&'a Block, usize, &'a Block, usize)> {
    // The side whose change starts first goes first. At one place, a text that starts with punctuation goes first,
    // thus the punctuation stays after its word.
    let key = |(block, _, old): &Side<'_>| {
        let next = block.text()[old.start..].chars().next();
        (old.start, next.is_some_and(char::is_whitespace), old.end)
    };
    if key(&sides[1]) < key(&sides[0]) {
        sides.reverse();
    }
    let [(first, first_part, first_old), (second, second_part, _)] = sides;
    let (start, end) = (first_part.start, first_part.end);
    let whole = &base[start..base.len() - (first.text().len() - end)];
    let after = &base[first_old.end..start + whole.len()];
    let (first_text, second_text) = (
        &first.text()[start..end],
        &second.text()[start..second_part.end],
    );
    // The second side ends with the words after the change of the first side: they go from the first side. The cut is
    // at the edge of a word, also when the first side joined two words, such as "note book" to "notebook".
    let ends = second_text.strip_suffix(after);
    let cut = first.text()[..end - after.len()].chars().next_back();
    let at_edge = is_edge(cut) || is_edge(after.chars().next());
    if !after.is_empty() && at_edge && ends.is_some_and(|rest| is_edge(rest.chars().next_back())) {
        return Some((first, end - after.len(), second, start));
    }
    // Both sides keep the whole part at one end, next to their new text: it goes from the second side.
    let first_keeps = first_text
        .strip_prefix(whole)
        .is_some_and(|rest| is_edge(rest.chars().next()))
        || first_text
            .strip_suffix(whole)
            .is_some_and(|rest| is_edge(rest.chars().next_back()));
    let second_keeps = second_text
        .strip_prefix(whole)
        .is_some_and(|rest| is_edge(rest.chars().next()));
    (!whole.is_empty() && first_keeps && second_keeps).then_some((
        first,
        end,
        second,
        start + whole.len(),
    ))
}

/// Whether `letter` is not a letter or a digit of a word, such as a space, a comma, or the end of a text.
fn is_edge(letter: Option<char>) -> bool {
    !letter.is_some_and(char::is_alphanumeric)
}

/// The bytes of `base` that `new` changes, as `difference` gives them. An end that is not at the edge of a word in
/// both texts moves as in `change`. Thus "Overstory" to "Overstory, a novel" keeps "Overstory", and "cat" to "cats"
/// changes the word.
pub(super) fn kept_edges(base: &str, new: &str) -> Range<usize> {
    let ((old, new_part), whole) = (difference(base, new), change(base, new).0);
    let start = match is_edge(base[old.start..].chars().next())
        && is_edge(new[old.start..].chars().next())
    {
        true => old.start,
        false => whole.start,
    };
    let end = match is_edge(base[..old.end].chars().next_back())
        && is_edge(new[..new_part.end].chars().next_back())
    {
        true => old.end,
        false => whole.end,
    };
    start..end
}
