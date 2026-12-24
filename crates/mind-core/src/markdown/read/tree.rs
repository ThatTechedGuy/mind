//! What: This file is responsible for the place of each block that Markdown gives: its depth, and
//! the parent that takes its text.
//! Why: an item, a quote, and a callout hold blocks in Markdown. In Mind they have a text of their
//! own, and the blocks after it are their children. Only a tab can be the child of a tabs block.
//! How: a list of the parents that are open, and the flat list of drafts. The first paragraph in a
//! parent becomes the text of the parent, and the next blocks go one level deeper. A tag that
//! closes also closes the parents inside it, but never an item or a quote around it. A block that
//! is alone in a tabs block gets a tab, and a tab that is alone gets a tabs block.

use mind_editor::{BlockKind, Colour, Spans};

use super::Draft;
use super::tags::Tag;

/// The depth of the deepest child that is not a tab. The parts of a table are two levels deeper.
const DEEPEST: u8 = u8::MAX - 3;

/// What holds blocks in Markdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Parent {
    Item,
    Quote,
    Callout,
    Toggle,
    Tabs,
    Tab,
    /// The children of the block before the tag.
    Inside,
}

/// A parent that is open.
struct Open {
    parent: Parent,
    /// The index of the draft of the parent. For `Inside`, the block that gets the children.
    block: usize,
    /// The depth of the children.
    depth: u8,
    /// True while the parent has no text and no child.
    empty: bool,
    /// The index of the last child.
    last: Option<usize>,
    /// True for a tabs block that Markdown does not have. It ends after its tabs.
    implied: bool,
}

/// The drafts of a Markdown text, and the parents that are open at its end.
#[derive(Default)]
pub(super) struct Tree {
    drafts: Vec<Draft>,
    open: Vec<Open>,
    /// The index of the last block at depth 0.
    last: Option<usize>,
}

impl Tree {
    /// The blocks, in their order.
    pub(super) fn finish(self) -> Vec<Draft> {
        self.drafts
    }

    /// Adds a block to the parent that is open, or gives the parent its text. Gives the depth of
    /// the block.
    pub(super) fn add(&mut self, kind: BlockKind, text: String, spans: Spans) -> u8 {
        self.make_room(kind == BlockKind::Tab);
        if let Some(open) = self.open.last_mut().filter(|open| open.empty) {
            open.empty = false;
            let draft = &mut self.drafts[open.block];
            let title = match (open.parent, kind) {
                (Parent::Toggle, BlockKind::Heading1) => BlockKind::ToggleHeading1 { open: true },
                (Parent::Toggle, BlockKind::Heading2) => BlockKind::ToggleHeading2 { open: true },
                (Parent::Toggle, BlockKind::Heading3) => BlockKind::ToggleHeading3 { open: true },
                (Parent::Toggle, BlockKind::Heading4) => BlockKind::ToggleHeading4 { open: true },
                _ => draft.kind,
            };
            if kind == BlockKind::Paragraph || title != draft.kind {
                draft.kind = title;
                draft.text = text;
                draft.spans = spans;
                return draft.depth;
            }
        }
        let depth = self.open.last().map_or(0, |open| open.depth);
        let last = Some(self.drafts.len());
        match self.open.last_mut() {
            Some(open) => open.last = last,
            None => self.last = last,
        }
        self.add_at(depth, kind, text, spans);
        depth
    }

    /// Adds a block at `depth`, such as a part of the table that is the last child.
    pub(super) fn add_at(&mut self, depth: u8, kind: BlockKind, text: String, spans: Spans) {
        self.drafts.push(Draft {
            kind,
            depth,
            text,
            spans,
        });
    }

    /// Adds `text` to the end of the last block.
    pub(super) fn add_to_last(&mut self, text: &str) {
        if let Some(last) = self.drafts.last_mut().filter(|_| !text.is_empty()) {
            if !last.text.is_empty() {
                last.text.push(' ');
            }
            last.text.push_str(text);
        }
    }

    /// Adds a block of `kind` that holds the next blocks, until `close`.
    pub(super) fn open(&mut self, parent: Parent, kind: BlockKind) {
        // A block that is not a paragraph always becomes a child.
        let depth = self.add(kind, String::new(), Spans::default());
        let depth = match parent {
            Parent::Tabs => depth + 1,
            _ => depth.saturating_add(1).min(DEEPEST),
        };
        self.open.push(Open {
            parent,
            block: self.drafts.len() - 1,
            depth,
            empty: parent != Parent::Tabs,
            last: None,
            implied: false,
        });
    }

    /// Closes the last item or quote, with the tags in it.
    pub(super) fn close(&mut self, parent: Parent) {
        if let Some(at) = self.open.iter().rposition(|open| open.parent == parent) {
            self.open.truncate(at);
        }
    }

    /// Makes the last open item a to-do.
    pub(super) fn make_todo(&mut self, checked: bool) {
        let item = |open: &&Open| open.parent == Parent::Item;
        if let Some(open) = self.open.iter().rev().find(item) {
            self.drafts[open.block].kind = BlockKind::Todo { checked };
        }
    }

    /// Does what the tag of a block says. False for a tag that closes a parent that is not open.
    pub(super) fn tag(&mut self, tag: &Tag) -> bool {
        let parent = match tag.name {
            "callout" => Parent::Callout,
            "toggle" => Parent::Toggle,
            "tabs" => Parent::Tabs,
            "tab" => Parent::Tab,
            _ => Parent::Inside,
        };
        if tag.closes {
            // The parents that a tag of this item or this quote opened.
            let tags = |open: &&Open| !matches!(open.parent, Parent::Item | Parent::Quote);
            let found = self.open.iter().rev().take_while(tags);
            let Some(inner) = found.map(|open| open.parent).position(|it| it == parent) else {
                return false;
            };
            self.open.truncate(self.open.len() - 1 - inner);
            return true;
        }
        match parent {
            Parent::Callout => {
                let colour = tag.colour.unwrap_or(Colour::Gray);
                self.open(parent, BlockKind::Callout { colour });
            }
            Parent::Toggle => self.open(parent, BlockKind::Toggle { open: true }),
            Parent::Tabs => self.open(parent, BlockKind::Tabs { active: 0 }),
            Parent::Tab => self.open(parent, BlockKind::Tab),
            Parent::Inside | Parent::Item | Parent::Quote => self.open_inside(),
        }
        true
    }

    /// Opens the children of the last child.
    fn open_inside(&mut self) {
        self.make_room(false);
        let (last, same) = match self.open.last_mut() {
            Some(open) => {
                open.empty = false;
                (open.last, open.depth)
            }
            None => (self.last, 0),
        };
        // The children of these kinds are only their own parts, thus the blocks go next to them.
        let holds = |at: &usize| {
            !matches!(
                self.drafts[*at].kind,
                BlockKind::Table(_) | BlockKind::Tabs { .. }
            )
        };
        let (block, depth) = match last.filter(holds) {
            Some(at) => (at, same.saturating_add(1).min(DEEPEST)),
            None => (last.unwrap_or(0), same),
        };
        self.open.push(Open {
            parent: Parent::Inside,
            block,
            depth,
            empty: false,
            last: None,
            implied: false,
        });
    }

    /// Makes the last parent one that can hold the next block, which is a tab or not a tab.
    fn make_room(&mut self, tab: bool) {
        let last = self.open.last().map(|open| (open.parent, open.implied));
        match (last, tab) {
            (Some((Parent::Tabs, _)), true) | (None, false) => {}
            // A tab ends the tab before it.
            (Some((Parent::Tab, _)), true) => {
                self.open.pop();
                self.make_room(true);
            }
            (_, true) => {
                self.open(Parent::Tabs, BlockKind::Tabs { active: 0 });
                if let Some(tabs) = self.open.last_mut() {
                    tabs.implied = true;
                }
            }
            (Some((Parent::Tabs, true)), false) => {
                self.open.pop();
            }
            (Some((Parent::Tabs, false)), false) => {
                self.open(Parent::Tab, BlockKind::Tab);
                if let Some(tab) = self.open.last_mut() {
                    tab.empty = false;
                }
            }
            (Some(_), false) => {}
        }
    }
}
