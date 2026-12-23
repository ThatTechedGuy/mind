//! What: This file is responsible for the links to pages in the text. It has the typed "[[", the
//! op that puts a link in the text, and the new text of the links after a rename of the page.
//! Why: as in Notion, "[[" and a page name make a link, and the text of a link is the title of its
//! page. A rename must change that text, but not the text of a link that the user changed. The Mac
//! app, the iPhone app, and the database must give the same result.
//! How: a link is a span with the address of `link::page_address`. The spans next to each other
//! with the address of one page are one link, thus a link with a bold word is still one link. When
//! its text is the old title, `rename` gives the ops for the new one. The history keeps these ops
//! apart from the edits of the user: `undo` takes them back, does its step, and does them again.
//! Thus ⌘Z never brings an old title back, and each op of the history fits the text.

use std::{ops::Range, sync::Arc};

use crate::{
    Block, Document, History, InlineStyle, Op, Spans,
    link::{page_address, page_of},
    model::Rename,
};
use uuid::Uuid;

/// The two characters that open the menu of the pages.
const OPEN: &str = "[[";

/// The text of a link to a page with the title `title`. A text with no letters cannot hold a link,
/// thus an empty title gives the word that the apps show for it.
pub fn text_of(title: &str) -> &str {
    if title.is_empty() { "Untitled" } else { title }
}

/// The byte offset of the "[[" that ends at `caret`, or `None` when the text before the caret does
/// not end with it. Code can have "[[" of its own, thus it opens no menu there.
pub fn opened_at(block: &Block, caret: usize) -> Option<usize> {
    let before = block.text().get(..caret)?;
    (!block.kind().is_code() && before.ends_with(OPEN)).then(|| caret - OPEN.len())
}

/// The page name that the user typed after the "[[" at byte `start` of `block`, up to `caret`.
/// `None` when the text there is not a name: the "[[" went, or a space or a "]" follows it.
pub fn typed_name(block: &Block, start: usize, caret: usize) -> Option<&str> {
    let name = block.text().get(start..caret)?.strip_prefix(OPEN)?;
    (!name.starts_with(' ') && !name.contains(']')).then_some(name)
}

/// The ops that put a link to `page`, which has the title `title`, in the place of the bytes
/// `typed` of block `block`. The typed text goes out first, thus an undo ends with it, and
/// `Caret::end_of` puts the caret after it. After the last op, it puts the caret after the link.
pub fn insert(
    document: &Document,
    block: usize,
    typed: Range<usize>,
    page: Uuid,
    title: &str,
) -> Vec<Op> {
    let data = &document.blocks()[block];
    let style = InlineStyle {
        link: Some(Arc::from(page_address(page))),
        ..data.spans().style_before(typed.end)
    };
    let text = text_of(title);
    vec![
        Op::DeleteText {
            block: data.id(),
            at: typed.start,
            text: data.text()[typed.clone()].to_owned(),
            spans: data.spans().slice(typed.clone()),
        },
        Op::InsertText {
            block: data.id(),
            at: typed.start,
            text: text.to_owned(),
            spans: Spans::whole(text.len(), style),
        },
    ]
}

/// The ops that give each link to the page of `rename` the new title, when its text is the old
/// title.
pub fn rename(document: &Document, rename: &Rename) -> Vec<Op> {
    let (from, to) = (text_of(&rename.from), text_of(&rename.to));
    let mut ops = Vec::new();
    for block in document.blocks() {
        if from == to || block.spans().is_empty() || block.kind().is_code() {
            continue;
        }
        // The last link comes first, thus the offsets of the others stay correct.
        for (range, style) in links_to(block, rename.page).into_iter().rev() {
            // Two links with nothing between them are one link here, with the title two times.
            let text = &block.text()[range.clone()];
            let times = text.len() / from.len();
            if text == from.repeat(times) {
                ops.extend(replace(block, range, &to.repeat(times), style));
            }
        }
    }
    ops
}

/// Takes back the last action of the user in `history`, or with `redo`, does the last undone one
/// again. Returns the ops for it, and then the ops that give the links the new titles again. The
/// caret goes to the last of the first ones. `document` is the document before them. `None` when
/// there is no such action.
pub fn undo(document: &Document, history: &mut History, redo: bool) -> Option<(Vec<Op>, Vec<Op>)> {
    let (ops, renames) = match redo {
        true => history.redo(),
        false => history.undo(),
    }?;
    let mut again = Vec::new();
    if renames.is_empty() {
        return Some((ops, again));
    }
    let mut after = document.clone();
    for op in &ops {
        after.apply(op);
    }
    for done in renames {
        let ops = rename(&after, &done);
        for op in &ops {
            after.apply(op);
        }
        again.extend(ops.iter().cloned());
        history.put_rename(done, ops);
    }
    Some((ops, again))
}

/// The links of `block` to `page`: the bytes of each, and the style of its first character.
fn links_to(block: &Block, page: Uuid) -> Vec<(Range<usize>, InlineStyle)> {
    let mut links: Vec<(Range<usize>, InlineStyle)> = Vec::new();
    for span in block.spans().iter() {
        if span.style.link.as_deref().and_then(page_of) != Some(page) {
            continue;
        }
        match links.last_mut() {
            Some((last, _)) if last.end == span.range.start => last.end = span.range.end,
            _ => links.push((span.range.clone(), span.style.clone())),
        }
    }
    links
}

/// The ops that put `new` with `style` in the place of the bytes `old` of `block`. The new text
/// goes in first, thus a caret after the old text stays after the new text.
fn replace(block: &Block, old: Range<usize>, new: &str, style: InlineStyle) -> [Op; 2] {
    [
        Op::InsertText {
            block: block.id(),
            at: old.start,
            text: new.to_owned(),
            spans: Spans::whole(new.len(), style),
        },
        Op::DeleteText {
            block: block.id(),
            at: old.start + new.len(),
            text: block.text()[old.clone()].to_owned(),
            spans: block.spans().slice(old),
        },
    ]
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{BlockId, Caret, Mark, Selection, format};

    /// The text of each block, with each link to `page` in brackets.
    fn shown(document: &Document, page: Uuid) -> Vec<String> {
        let blocks = document.blocks().iter();
        blocks
            .map(|block| {
                let mut text = block.text().to_owned();
                for (range, _) in links_to(block, page).into_iter().rev() {
                    text.insert(range.end, ']');
                    text.insert(range.start, '[');
                }
                text
            })
            .collect()
    }

    fn document(texts: &[&str]) -> Document {
        let block = |text: &&str| Block::new(BlockId::new(), (*text).to_owned());
        Document::new(texts.iter().map(block).collect())
    }

    fn apply(document: &mut Document, ops: &[Op]) {
        for op in ops {
            document.apply(op);
        }
    }

    #[test]
    fn a_rename_changes_only_the_links_with_the_old_title() {
        let (page, other) = (Uuid::now_v7(), Uuid::now_v7());
        let mut document = document(&["a [[pl b [[x", "[[", "Plan"]);
        // Two links in one block, the last one first, and a link with the title of no letters.
        for (block, typed, page, title) in [
            (0, 9..12, page, "Plan"),
            (0, 2..6, page, "Plan"),
            (1, 0..2, other, ""),
        ] {
            let ops = insert(&document, block, typed.clone(), page, title);
            apply(&mut document, &ops);
            // The caret goes after the link, and an undo puts it after the typed text again.
            let after = Caret::end_of(&ops[1], block, &document).offset;
            assert_eq!(after, typed.start + text_of(title).len());
            let mut before = document.clone();
            let undo: Vec<Op> = ops.iter().rev().map(Op::inverse).collect();
            apply(&mut before, &undo);
            assert_eq!(Caret::end_of(&undo[1], block, &before).offset, typed.end);
        }
        assert_eq!(
            shown(&document, page),
            ["a [Plan] b [Plan]", "Untitled", "Plan"]
        );

        // A bold letter in a link does not cut the link. A changed text stays.
        let bold = Selection {
            anchor: Caret::new(0, 3),
            head: Caret::new(0, 4),
        };
        document.apply(&format::toggle_mark(&document, bold, Mark::Bold).unwrap());
        let id = document.blocks()[0].id();
        document.apply(&Op::InsertText {
            block: id,
            at: 11,
            text: "s".to_owned(),
            spans: Spans::default(),
        });
        let step = |document: &mut Document, page, from: &str, to: &str| {
            let done = Rename {
                page,
                from: from.to_owned(),
                to: to.to_owned(),
            };
            let ops = rename(document, &done);
            apply(document, &ops);
        };
        step(&mut document, page, "Plan", "Goal ✓");
        assert_eq!(shown(&document, page)[0], "a [Goal ✓] b [Pl]s[an]");
        step(&mut document, other, "", "Trip");
        step(&mut document, page, "Goal ✓", "");
        assert_eq!(
            shown(&document, page),
            ["a [Untitled] b [Pl]s[an]", "Trip", "Plan"]
        );
        assert_eq!(shown(&document, other)[1], "[Trip]");
        // Two links with nothing between them both change.
        for at in [0, 4] {
            let ops = insert(&document, 1, at..4, other, "Trip");
            apply(&mut document, &ops);
        }
        step(&mut document, other, "Trip", "Way");
        assert_eq!(shown(&document, other)[1], "[WayWay]");
    }

    #[test]
    fn a_name_ends_at_a_bracket_or_a_first_space() {
        let block = Block::new(BlockId::new(), "é [[My page]]".to_owned());
        assert_eq!(opened_at(&block, 5), Some(3));
        assert_eq!(opened_at(&block, 4), None);
        assert_eq!(typed_name(&block, 3, 12), Some("My page"));
        assert_eq!(typed_name(&block, 3, 5), Some(""));
        assert_eq!(typed_name(&block, 3, 13), None);
        assert_eq!(typed_name(&block, 3, 4), None);
        let block = Block::new(BlockId::new(), "[[ -f x".to_owned());
        assert_eq!(typed_name(&block, 0, 3), None);
        let code = crate::BlockKind::Code { language: None };
        assert_eq!(opened_at(&block.with_kind(code, 0), 2), None);
    }

    /// Random edits, links, renames, undos, and redos. A rename between them must not break an op
    /// of the history. After undo of all, the document is the first one with the last titles, and
    /// after redo of all, it is the last one.
    #[test]
    fn undo_and_redo_keep_the_new_titles() {
        for seed in 0..500_u64 {
            let mut state = seed;
            let mut below = |n: usize| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (state >> 33) as usize % n.max(1)
            };
            let pages = [Uuid::from_u128(1), Uuid::from_u128(2)];
            let mut titles = [String::from("Plan"), String::new()];
            let mut page = document(&["one", "two", ""]);
            for (index, title) in titles.iter().enumerate() {
                let ops = insert(&page, index, 0..0, pages[index], title);
                apply(&mut page, &ops);
            }
            let (mut first, mut history) = (page.clone(), History::default());
            let mut now = Instant::now();
            for _ in 0..25 {
                let mut caret = || {
                    let block = below(page.blocks().len());
                    let text = page.blocks()[block].text();
                    Caret::new(block, text.floor_char_boundary(below(text.len() + 1)))
                };
                let (anchor, head) = (caret(), caret());
                let ops = match below(8) {
                    0 | 1 => {
                        let index = below(2);
                        let done = Rename {
                            page: pages[index],
                            from: titles[index].clone(),
                            to: ["Plan", "", "Goal é", "Trip"][below(4)].to_owned(),
                        };
                        titles[index] = done.to.clone();
                        let ops = rename(&first, &done);
                        apply(&mut first, &ops);
                        let ops = rename(&page, &done);
                        apply(&mut page, &ops);
                        history.push_rename(done, ops);
                        continue;
                    }
                    2 | 3 => {
                        let redo = below(3) == 0;
                        if let Some((ops, again)) = undo(&page, &mut history, redo) {
                            apply(&mut page, &[ops, again].concat());
                        }
                        continue;
                    }
                    4 => Selection { anchor, head }.delete(&page).unwrap_or_default(),
                    5 => {
                        let index = below(2);
                        let at = head.offset..head.offset;
                        insert(&page, head.block, at, pages[index], &titles[index])
                    }
                    6 => Selection::caret(head).paste("x\ny", &page).unwrap().0,
                    _ => vec![Op::InsertText {
                        block: page.blocks()[head.block].id(),
                        at: head.offset,
                        text: "k".to_owned(),
                        spans: Spans::default(),
                    }],
                };
                for op in ops {
                    page.apply(&op);
                    history.push(op);
                }
                now += Duration::from_millis(below(1500) as u64);
                history.close(now);
            }
            while let Some((ops, again)) = undo(&page, &mut history, true) {
                apply(&mut page, &[ops, again].concat());
            }
            let last = page.clone();
            while let Some((ops, again)) = undo(&page, &mut history, false) {
                apply(&mut page, &[ops, again].concat());
            }
            assert_eq!(page, first, "seed {seed}: undo");
            while let Some((ops, again)) = undo(&page, &mut history, true) {
                apply(&mut page, &[ops, again].concat());
            }
            assert_eq!(page, last, "seed {seed}: redo");
        }
    }
}
