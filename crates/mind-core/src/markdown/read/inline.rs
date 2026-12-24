//! What: This file is responsible for the text of one block that comes from Markdown. It collects
//! the pieces of the text, and gives the text with its styles.
//! Why: Markdown nests its styles, and the tags such as `<u>` can start and end anywhere. A block
//! of Mind has one flat list of styled ranges.
//! How: the reader adds the pieces in their order. `finish` first finds the two tags of each pair,
//! because a tag with no partner is text. Then it goes over the pieces with the list of the styles
//! that are open. A picture cuts the text into two parts, because a picture is a block.

use std::collections::HashSet;
use std::sync::Arc;

use mind_editor::{Colour, InlineStyle, Mark, Picture, Spans};
use pulldown_cmark::CowStr;

use super::super::text::Styled;
use super::tags::Tag;

/// One change of the style.
#[derive(Clone)]
pub(super) enum Change {
    Mark(Mark),
    Colour(Colour),
    Highlight(Colour),
    /// A link to an address, with its title, which is often empty.
    Link(Arc<str>, String),
}

/// A piece of the text of a block.
pub(super) enum Piece<'a> {
    Text(CowStr<'a>),
    Code(CowStr<'a>),
    /// The start of a style of Markdown.
    Open(Change),
    /// The end of the last style of Markdown that is open.
    Close,
    /// A tag, such as `<u>`, or other HTML.
    Html(CowStr<'a>),
    Picture(Picture),
    /// The end of a part, after the words that describe a picture.
    Cut,
}

/// A part of a text: a text with its styles, or a picture.
pub(super) enum Part {
    Text(String, Spans),
    Picture(Picture),
}

/// A style that is open.
struct Open {
    /// The index of the piece that opened it.
    piece: usize,
    change: Change,
    /// True when the address of a link is on some text.
    shown: bool,
}

/// The parts of the text of `pieces`. No part is empty.
pub(super) fn finish(pieces: &[Piece]) -> Vec<Part> {
    let pairs = pairs(pieces);
    let mut parts = Vec::new();
    let mut text = Writer::default();
    let mut markdown: Vec<usize> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(piece) => text.push(piece),
            Piece::Code(piece) => {
                text.open(index, Change::Mark(Mark::Code));
                text.push(piece);
                text.close(index);
            }
            Piece::Open(change) => {
                markdown.push(index);
                text.open(index, change.clone());
            }
            Piece::Close => {
                if let Some(opened) = markdown.pop() {
                    text.close(opened);
                }
            }
            Piece::Html(raw) => match (Tag::parse(raw), pairs[index]) {
                (Some(tag), _) if tag.is_break() => text.push("\n"),
                (Some(tag), Some(_)) if !tag.closes => {
                    if let Some(change) = change(&tag) {
                        text.open(index, change);
                    }
                }
                (_, Some(opened)) => text.close(opened),
                (_, None) => text.push(raw),
            },
            Piece::Picture(picture) => {
                text.cut(&mut parts);
                parts.push(Part::Picture(*picture));
            }
            Piece::Cut => text.cut(&mut parts),
        }
    }
    text.cut(&mut parts);
    let lost = lost_addresses(pieces, &parts);
    for address in lost {
        let link = InlineStyle {
            link: Some(address.clone()),
            ..InlineStyle::default()
        };
        let spans = Spans::whole(address.len(), link);
        parts.push(Part::Text(address.to_string(), spans));
    }
    parts
}

/// The addresses that are on no text of `parts`: those of links on spaces at an end of the text.
fn lost_addresses(pieces: &[Piece], parts: &[Part]) -> Vec<Arc<str>> {
    let mut lost: Vec<Arc<str>> = Vec::new();
    for piece in pieces {
        if let Piece::Open(Change::Link(address, _)) = piece
            && !address.is_empty()
        {
            lost.push(address.clone());
        }
    }
    if lost.is_empty() {
        return lost;
    }
    let mut shown = HashSet::new();
    for part in parts {
        if let Part::Text(_, spans) = part {
            shown.extend(spans.iter().filter_map(|span| span.style.link.as_deref()));
        }
    }
    lost.retain(|address| !shown.contains(&**address));
    lost
}

/// The style of a tag, or `None` for a tag that Mind does not know.
fn change(tag: &Tag) -> Option<Change> {
    Some(match tag.name.to_ascii_lowercase().as_str() {
        "b" | "strong" => Change::Mark(Mark::Bold),
        "i" | "em" => Change::Mark(Mark::Italic),
        "u" => Change::Mark(Mark::Underline),
        "s" | "del" | "strike" => Change::Mark(Mark::Strikethrough),
        "code" => Change::Mark(Mark::Code),
        "span" => Change::Colour(tag.colour?),
        "mark" => Change::Highlight(tag.colour.unwrap_or(Colour::Yellow)),
        _ => return None,
    })
}

/// The index of the partner of each piece that is a tag of a pair with a known style.
fn pairs(pieces: &[Piece]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; pieces.len()];
    // The tags that wait for their partner, with their names. Only a few names have a style, thus
    // the list of names stays short.
    let mut waiting: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, piece) in pieces.iter().enumerate() {
        let Piece::Html(raw) = piece else { continue };
        let Some(tag) = Tag::parse(raw) else { continue };
        let name = tag.name.to_ascii_lowercase();
        let known = change(&tag).is_some();
        if !known && name != "span" {
            continue;
        }
        let at = match waiting.iter().position(|(waits, _)| *waits == name) {
            Some(at) => at,
            None => {
                waiting.push((name, Vec::new()));
                waiting.len() - 1
            }
        };
        let opened = &mut waiting[at].1;
        if !tag.closes {
            opened.push(index);
        } else if let Some(start) = opened.pop() {
            // The end of a `<span>` with no colour of Mind is text, as its start is.
            let Piece::Html(raw) = &pieces[start] else {
                continue;
            };
            if Tag::parse(raw).is_some_and(|tag| change(&tag).is_some()) {
                pairs[start] = Some(index);
                pairs[index] = Some(start);
            }
        }
    }
    pairs
}

/// The text that grows, and the styles that are open at its end.
#[derive(Default)]
struct Writer {
    styled: Styled,
    open: Vec<Open>,
    style: InlineStyle,
}

impl Writer {
    /// Adds `text` with the styles that are open.
    fn push(&mut self, text: &str) {
        self.styled.push(text, &self.style);
        if !text.is_empty() {
            let link = |open: &&mut Open| matches!(open.change, Change::Link(..));
            if let Some(link) = self.open.iter_mut().rev().find(link) {
                link.shown = true;
            }
        }
    }

    /// Opens the style `change` of piece `piece`.
    fn open(&mut self, piece: usize, change: Change) {
        self.open.push(Open {
            piece,
            change,
            shown: false,
        });
        self.restyle();
    }

    /// Closes the style that piece `piece` opened.
    fn close(&mut self, piece: usize) {
        let Some(at) = self.open.iter().rposition(|open| open.piece == piece) else {
            return;
        };
        if let (Change::Link(address, _), false) = (&self.open[at].change, self.open[at].shown) {
            // A link with no text, or around another link, shows its address.
            let address = address.clone();
            let style = InlineStyle {
                link: Some(address.clone()),
                ..self.style.clone()
            };
            self.styled.push(&address, &style);
        }
        let closed = self.open.remove(at);
        self.restyle();
        if let Change::Link(_, title) = closed.change
            && !title.is_empty()
        {
            self.push(&format!(" ({title})"));
        }
    }

    /// Sets the style from the list of the open styles.
    fn restyle(&mut self) {
        self.style = InlineStyle::default();
        for open in &self.open {
            match &open.change {
                Change::Mark(mark) => self.style.marks = self.style.marks.with(*mark),
                Change::Colour(colour) => self.style.colour = *colour,
                Change::Highlight(colour) => self.style.highlight = *colour,
                Change::Link(address, _) => self.style.link = Some(address.clone()),
            }
        }
    }

    /// Ends a part of the text. The open styles go on in the next part.
    fn cut(&mut self, parts: &mut Vec<Part>) {
        let (text, spans) = std::mem::take(&mut self.styled).finish();
        if !text.is_empty() {
            parts.push(Part::Text(text, spans));
        }
    }
}
