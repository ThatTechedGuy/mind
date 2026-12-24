//! What: This file is responsible for the blocks of a Markdown text. It goes over the parts that
//! the Markdown parser finds, and makes one draft for each block.
//! Why: an AI assistant writes Markdown in many forms, with long lines cut into short ones and
//! lists with other indents. Each form must give the same blocks, and no text can go away.
//! How: `tags::isolate` prepares the tags, and `pulldown-cmark` parses the Markdown. `Reader` gets
//! its events, one by one, and `tree` keeps the parents that are open: items, quotes, and tags.
//! `inline` makes the text of a block. The parser drops a link definition that no link uses, and
//! the last cells of a row that is too long. `Reader` finds both in the source: the first becomes
//! text in a second pass, and the others go into the last cell.

mod inline;
mod tags;
mod tree;

use std::collections::HashSet;
use std::ops::Range;

use mind_editor::{Artifact, AssetId, BlockKind, InlineStyle, Mark, Picture, Spans, Table};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, HeadingLevel, LinkType, Options, Parser};
use pulldown_cmark::{Tag as Start, TagEnd as End};
use uuid::Uuid;

use super::language;
use super::text::Styled;
use inline::{Change, Part, Piece};
use tags::Tag;
use tree::{Parent, Tree};

/// A block that Markdown gives. It has no id. `edit` compares drafts, thus two blocks that look
/// the same in Markdown are equal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct Draft {
    pub(super) kind: BlockKind,
    pub(super) depth: u8,
    pub(super) text: String,
    pub(super) spans: Spans,
}

/// The blocks of `markdown`, from depth 0.
pub(super) fn read(markdown: &str) -> Vec<Draft> {
    let lines = match markdown.contains('\r') {
        true => markdown.replace("\r\n", "\n").replace('\r', "\n"),
        false => markdown.to_owned(),
    };
    let mut source = tags::isolate(&lines);
    let mut reader = Reader::run(&source);
    let lost = reader.lost_definitions();
    if !lost.is_empty() {
        // An escape makes the definition a paragraph.
        let mut escaped = String::with_capacity(source.len() + lost.len());
        let mut end = 0;
        for at in lost {
            escaped.push_str(&source[end..at]);
            escaped.push('\\');
            end = at;
        }
        escaped.push_str(&source[end..]);
        drop(reader);
        source = escaped;
        reader = Reader::run(&source);
    }
    reader.tree.finish()
}

struct Reader<'a> {
    source: &'a str,
    tree: Tree,
    /// True for each open list that has numbers.
    lists: Vec<bool>,
    /// The pieces of the text of the current block.
    pieces: Vec<Piece<'a>>,
    /// The kind of the current block, when it has a text or code.
    leaf: Option<BlockKind>,
    /// The code or the HTML of the current block, which has no styles.
    raw: Option<String>,
    /// The title of each open image that is a picture of Mind, or `None` for another image.
    images: Vec<Option<CowStr<'a>>>,
    /// The depth of the table that the reader is in, and the end of its last cell in the source.
    table: Option<(u8, usize)>,
    /// The parts of the source that gave a block or a text, in their order.
    covered: Vec<Range<usize>>,
    /// The starts of the link definitions that a link uses.
    used: HashSet<usize>,
}

impl<'a> Reader<'a> {
    /// Reads all of `source`.
    fn run(source: &'a str) -> Self {
        let options =
            Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
        let mut events = Parser::new_ext(source, options).into_offset_iter();
        let mut reader = Self {
            source,
            tree: Tree::default(),
            lists: Vec::new(),
            pieces: Vec::new(),
            leaf: None,
            raw: None,
            images: Vec::new(),
            table: None,
            covered: Vec::new(),
            used: HashSet::new(),
        };
        while let Some((event, range)) = events.next() {
            if let Event::Start(Start::Link { id, .. } | Start::Image { id, .. }) = &event
                && let Some(definition) = events.reference_definitions().get(id)
            {
                reader.used.insert(definition.span.start);
            }
            reader.event(event, range);
        }
        reader.flush();
        reader
    }

    fn event(&mut self, event: Event<'a>, range: Range<usize>) {
        let holder = matches!(
            event,
            Event::Start(Start::List(_) | Start::Item | Start::BlockQuote(_)) | Event::End(_)
        );
        match self.covered.last_mut() {
            _ if holder => {}
            // The box of a to-do comes after the start of its paragraph, but it is before it.
            Some(last) if range.start <= last.end => {
                *last = last.start.min(range.start)..last.end.max(range.end);
            }
            _ => self.covered.push(range.clone()),
        }
        match event {
            Event::Start(start) => self.start(start),
            Event::End(end) => self.end(end, range.end),
            Event::Text(text) => match &mut self.raw {
                Some(raw) => raw.push_str(&text),
                None => self.piece(Piece::Text(text)),
            },
            Event::Html(html) => {
                if let Some(raw) = &mut self.raw {
                    raw.push_str(&html);
                }
            }
            Event::Code(code) => self.piece(Piece::Code(code)),
            Event::InlineHtml(html) => self.piece(Piece::Html(html)),
            Event::SoftBreak => self.piece(Piece::Text(" ".into())),
            Event::HardBreak => self.piece(Piece::Text("\n".into())),
            Event::Rule => {
                self.flush();
                self.tree
                    .add(BlockKind::Divider, String::new(), Spans::default());
            }
            Event::TaskListMarker(checked) => self.tree.make_todo(checked),
            // The options of the parser do not turn these on.
            Event::FootnoteReference(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                self.piece(Piece::Text(text));
            }
        }
    }

    fn start(&mut self, start: Start<'a>) {
        match start {
            Start::Paragraph => self.leaf(BlockKind::Paragraph),
            Start::Heading { level, .. } => self.leaf(match level {
                HeadingLevel::H1 => BlockKind::Heading1,
                HeadingLevel::H2 => BlockKind::Heading2,
                HeadingLevel::H3 => BlockKind::Heading3,
                HeadingLevel::H4 | HeadingLevel::H5 | HeadingLevel::H6 => BlockKind::Heading4,
            }),
            Start::CodeBlock(kind) => {
                self.leaf(match kind {
                    CodeBlockKind::Fenced(info) => code_kind(&info),
                    CodeBlockKind::Indented => BlockKind::Code { language: None },
                });
                self.raw = Some(String::new());
            }
            Start::HtmlBlock => {
                self.flush();
                self.raw = Some(String::new());
            }
            Start::BlockQuote(_) => {
                self.flush();
                self.tree.open(Parent::Quote, BlockKind::Quote);
            }
            Start::List(number) => {
                self.flush();
                self.lists.push(number.is_some());
            }
            Start::Item => {
                self.flush();
                let kind = match self.lists.last() {
                    Some(true) => BlockKind::NumberedItem,
                    _ => BlockKind::BulletItem,
                };
                self.tree.open(Parent::Item, kind);
            }
            Start::Table(_) => {
                self.flush();
                let table = Table {
                    header_row: true,
                    ..Table::NEW
                };
                let depth = self
                    .tree
                    .add(BlockKind::Table(table), String::new(), Spans::default());
                self.table = Some((depth, 0));
            }
            Start::TableHead | Start::TableRow => {
                self.table_part(BlockKind::TableRow, 1, String::new(), Spans::default());
            }
            Start::TableCell => self.pieces.clear(),
            Start::Emphasis => self.piece(Piece::Open(Change::Mark(Mark::Italic))),
            Start::Strong => self.piece(Piece::Open(Change::Mark(Mark::Bold))),
            Start::Strikethrough => {
                self.piece(Piece::Open(Change::Mark(Mark::Strikethrough)));
            }
            Start::Link {
                link_type,
                dest_url,
                title,
                ..
            } => {
                let address = match link_type {
                    LinkType::Email => format!("mailto:{dest_url}").into(),
                    _ => (*dest_url).into(),
                };
                self.piece(Piece::Open(Change::Link(address, title.to_string())));
            }
            Start::Image {
                dest_url, title, ..
            } => {
                let picture = match self.table {
                    // A cell cannot hold a picture.
                    Some(_) => None,
                    None => picture(&dest_url),
                };
                match picture {
                    Some(picture) => {
                        self.piece(Piece::Picture(picture));
                        self.images.push(Some(title));
                    }
                    None => {
                        let change = Change::Link((*dest_url).into(), title.to_string());
                        self.piece(Piece::Open(change));
                        self.images.push(None);
                    }
                }
            }
            // The options of the parser do not turn these on.
            Start::FootnoteDefinition(_)
            | Start::DefinitionList
            | Start::DefinitionListTitle
            | Start::DefinitionListDefinition
            | Start::MetadataBlock(_)
            | Start::Superscript
            | Start::Subscript => {}
        }
    }

    /// Ends a part of the Markdown, whose last byte in the source is before `at`.
    fn end(&mut self, end: End, at: usize) {
        match end {
            End::Paragraph | End::Heading(_) => self.flush(),
            End::CodeBlock => {
                let mut code = self.raw.take().unwrap_or_default();
                if code.ends_with('\n') {
                    code.pop();
                }
                let kind = self.leaf.take().unwrap_or_default();
                self.tree.add(kind, code, Spans::default());
            }
            End::HtmlBlock => self.html(),
            End::BlockQuote(_) => {
                self.flush();
                self.tree.close(Parent::Quote);
            }
            End::Item => {
                self.flush();
                self.tree.close(Parent::Item);
            }
            End::List(_) => {
                self.lists.pop();
            }
            End::Table => self.table = None,
            End::TableCell => {
                let mut parts = inline::finish(&self.pieces).into_iter();
                self.pieces.clear();
                let (text, spans) = match parts.next() {
                    Some(Part::Text(text, spans)) => (text, spans),
                    Some(Part::Picture(_)) | None => Default::default(),
                };
                self.table_part(BlockKind::CELL, 2, text, spans);
                // An address that is on no text of the cell.
                for part in parts {
                    if let Part::Text(text, _) = part {
                        self.tree.add_to_last(&text);
                    }
                }
                self.table = self.table.map(|(depth, _)| (depth, at));
            }
            End::TableHead | End::TableRow => {
                let last = self.table.map_or(at, |(_, last)| last);
                let more = self.source.get(last..at).unwrap_or_default();
                let more = more.trim_matches(|c: char| c == '|' || c.is_whitespace());
                self.tree.add_to_last(more);
            }
            End::Emphasis | End::Strong | End::Strikethrough | End::Link => {
                self.piece(Piece::Close);
            }
            End::Image => match self.images.pop().flatten() {
                Some(title) => {
                    self.piece(Piece::Text(title));
                    self.piece(Piece::Cut);
                }
                None => self.piece(Piece::Close),
            },
            End::FootnoteDefinition
            | End::DefinitionList
            | End::DefinitionListTitle
            | End::DefinitionListDefinition
            | End::MetadataBlock(_)
            | End::Superscript
            | End::Subscript => {}
        }
    }

    /// Starts a block of `kind`.
    fn leaf(&mut self, kind: BlockKind) {
        self.flush();
        self.leaf = Some(kind);
    }

    /// Adds a piece to the text of the current block. The text of an item has no start of its own.
    fn piece(&mut self, piece: Piece<'a>) {
        if self.table.is_none() {
            self.leaf.get_or_insert_default();
        }
        self.pieces.push(piece);
    }

    /// Adds the current block to the tree. A picture in its text makes several blocks.
    fn flush(&mut self) {
        let Some(kind) = self.leaf.take() else {
            return;
        };
        let parts = inline::finish(&self.pieces);
        self.pieces.clear();
        if parts.is_empty() {
            self.tree.add(kind, String::new(), Spans::default());
        }
        for part in parts {
            match part {
                Part::Text(text, spans) => self.tree.add(kind, text, spans),
                Part::Picture(picture) => {
                    self.tree
                        .add(BlockKind::Image(picture), String::new(), Spans::default())
                }
            };
        }
    }

    /// Adds a row or a cell of the table, `below` levels under the table.
    fn table_part(&mut self, kind: BlockKind, below: u8, text: String, spans: Spans) {
        if let Some((table, _)) = self.table {
            self.tree.add_at(table + below, kind, text, spans);
        }
    }

    /// Ends a part of raw HTML: a tag of Mind, empty paragraphs, or text.
    fn html(&mut self) {
        let raw = self.raw.take().unwrap_or_default();
        let tag = Tag::parse(raw.trim());
        if tag.is_some_and(|tag| tag.is_block() && self.tree.tag(&tag)) {
            return;
        }
        if raw
            .split_whitespace()
            .all(|word| Tag::parse(word).is_some_and(|tag| tag.is_break()))
        {
            for _ in raw.split_whitespace() {
                self.tree
                    .add(BlockKind::Paragraph, String::new(), Spans::default());
            }
            return;
        }
        let mut text = Styled::default();
        text.push(&raw, &InlineStyle::default());
        let (text, spans) = text.finish();
        self.tree.add(BlockKind::Paragraph, text, spans);
    }

    /// The starts of the link definitions that no link uses. The parser drops them, and also a
    /// second definition of the same name.
    fn lost_definitions(&self) -> Vec<usize> {
        if !self.source.contains("]:") {
            return Vec::new();
        }
        let mut line_start = 0;
        let mut lost = Vec::new();
        for line in self.source.split_inclusive('\n') {
            let at = line_start + tags::prefix(line);
            line_start += line.len();
            let part = self.covered.partition_point(|part| part.end <= at);
            let covered = self.covered.get(part).is_some_and(|part| part.start <= at);
            if self.source[at..].starts_with('[') && !covered && !self.used.contains(&at) {
                lost.push(at);
            }
        }
        lost
    }
}

/// The kind of a block of code with the words `info` after its fence.
fn code_kind(info: &str) -> BlockKind {
    if info.split_whitespace().eq(["html", "artifact"]) {
        return BlockKind::Artifact(Artifact::NEW);
    }
    let word = info.split([' ', '\t', ',', '{', ':']).next();
    BlockKind::Code {
        language: word.and_then(language::from_word),
    }
}

/// The picture with the address `address`, or `None` when the address is not one of a file of Mind.
/// No address is an empty picture block.
fn picture(address: &str) -> Option<Picture> {
    if address.is_empty() {
        return Some(Picture::EMPTY);
    }
    let id = Uuid::try_parse(address.strip_prefix("mind://file/")?).ok()?;
    Some(Picture::new(AssetId::from_uuid(id), (0, 0)))
}
