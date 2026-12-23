//! What: This file is responsible for the edits of whole blocks: turn into, duplicate, delete,
//! indent, move, select, and a new block.
//! Why: the block menu, the bar of the selected blocks, and a drag of the iPhone app must follow the
//! rules of the Mac app.
//! How: each call names one block. When the block is one of the selected blocks, the call changes all
//! of them, as on the Mac. A drop comes as the row below the gap and the depth under the finger. The
//! rules are in `mind_editor`: `outline`, `shortcut`, and `table`.

use std::ops::Range;

use boltffi::*;
use mind_editor::{
    Block, BlockId, BlockKind, Caret, Op, outline, shortcut,
    table::{self, TableAction, TablePart},
};
use uuid::Uuid;

use super::{Change, Editor, State};
use crate::lock;

/// A kind that the user can give to a block.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs, reason = "`BlockKind` tells what each one is")]
pub enum KindChoice {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    Heading4,
    Bullet,
    Numbered,
    Todo,
    Toggle,
    ToggleHeading1,
    ToggleHeading2,
    ToggleHeading3,
    ToggleHeading4,
    Quote,
    Divider,
    Code,
    Callout,
    Tabs,
    Image,
    Artifact,
    Table,
}

impl From<BlockKind> for KindChoice {
    fn from(kind: BlockKind) -> Self {
        match kind {
            // The user cannot pick a tab or a part of a table.
            BlockKind::Paragraph
            | BlockKind::Tab
            | BlockKind::TableRow
            | BlockKind::TableCell { .. } => Self::Paragraph,
            BlockKind::Heading1 => Self::Heading1,
            BlockKind::Heading2 => Self::Heading2,
            BlockKind::Heading3 => Self::Heading3,
            BlockKind::Heading4 => Self::Heading4,
            BlockKind::BulletItem => Self::Bullet,
            BlockKind::NumberedItem => Self::Numbered,
            BlockKind::Todo { .. } => Self::Todo,
            BlockKind::Toggle { .. } => Self::Toggle,
            BlockKind::ToggleHeading1 { .. } => Self::ToggleHeading1,
            BlockKind::ToggleHeading2 { .. } => Self::ToggleHeading2,
            BlockKind::ToggleHeading3 { .. } => Self::ToggleHeading3,
            BlockKind::ToggleHeading4 { .. } => Self::ToggleHeading4,
            BlockKind::Quote => Self::Quote,
            BlockKind::Divider => Self::Divider,
            BlockKind::Code { .. } => Self::Code,
            BlockKind::Callout { .. } => Self::Callout,
            BlockKind::Tabs { .. } => Self::Tabs,
            BlockKind::Image(_) => Self::Image,
            BlockKind::Artifact(_) => Self::Artifact,
            BlockKind::Table(_) => Self::Table,
        }
    }
}

impl From<KindChoice> for BlockKind {
    fn from(choice: KindChoice) -> Self {
        let mut all = Self::ALL.into_iter();
        all.find(|&kind| KindChoice::from(kind) == choice)
            .expect("each choice is in the list")
    }
}

/// All the kinds that the user can pick, in the order of the menus.
#[export]
pub fn kind_choices() -> Vec<KindChoice> {
    BlockKind::ALL.into_iter().map(KindChoice::from).collect()
}

/// The name of `kind` in the menus.
#[export]
pub fn kind_name(kind: KindChoice) -> String {
    BlockKind::from(kind).name().to_owned()
}

#[export]
impl Editor {
    /// Selects the block `block`, or with `extend`, all the blocks from the first selected block to
    /// it.
    pub fn select(&self, block: Uuid, extend: bool) {
        let mut state = lock(&self.state);
        let head = BlockId::from_uuid(block);
        let anchor = state.selected.filter(|_| extend).map(|(anchor, _)| anchor);
        state.selected = Some((anchor.unwrap_or(head), head));
    }

    /// Ends the selection of blocks.
    pub fn end_selection(&self) {
        lock(&self.state).selected = None;
    }

    /// Gives the block `block` the kind `kind`.
    pub fn turn_into(&self, block: Uuid, kind: KindChoice) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            if state.is_selected(index) {
                let op = state
                    .block_selection()?
                    .turn_into(&state.document, kind.into());
                state.edit(op);
                return None;
            }
            let turned = shortcut::turn_into(&state.document, index, 0..0, kind.into());
            state.edit_to(turned)
        })
    }

    /// Puts a copy of the block `block` and its children below them.
    pub fn duplicate(&self, block: Uuid) -> Change {
        self.change(|state| {
            let op = outline::duplicate(&state.document, state.index(block)?);
            state.edit_to_end(vec![op])
        })
    }

    /// Removes the block `block` with its children. The last row of a table takes the table with it.
    pub fn remove(&self, block: Uuid) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            if state.is_table_row(index) && !state.is_selected(index) {
                let row = TablePart::Row(index);
                let (ops, caret) = table::edit(&state.document, row, TableAction::DeleteRow, None)?;
                state.edit(ops);
                return caret;
            }
            let blocks = state.blocks_of(index);
            state.selected = None;
            state.edit_to_end(outline::remove(&state.document, blocks))
        })
    }

    /// Moves the block `block` with its children one level deeper, or one level back for `back`.
    pub fn indent(&self, block: Uuid, back: bool) -> Change {
        self.change(|state| {
            let blocks = state.blocks_of(state.index(block)?);
            let by = if back { -1 } else { 1 };
            state.edit(outline::indent(&state.document, blocks, by));
            None
        })
    }

    /// Moves the block `block` past the block above it, or for `down`, past the block below it.
    pub fn move_step(&self, block: Uuid, down: bool) -> Change {
        self.change(|state| {
            let blocks = state.blocks_of(state.index(block)?);
            state.edit(outline::move_step(&state.document, blocks, down));
            None
        })
    }

    /// The depth that the block `block` gets at a drop above row `row`, with the finger at `depth`,
    /// or `nil` when it cannot go there. A row of a table can go only to another place in its table.
    pub fn drop_depth(&self, block: Uuid, row: u32, depth: u32) -> Option<u32> {
        let state = lock(&self.state);
        let index = state.index(block)?;
        let at = state.gap(row);
        if state.is_table_row(index) {
            let table = table::table_of(&state.document, index)?;
            state.table_gap(table, at)?;
            return Some(state.document.blocks()[table].depth().into());
        }
        state.legal_depth(state.blocks_of(index), at, depth)
    }

    /// Moves the block `block` with its children above row `row`, with the finger at `depth`.
    pub fn move_to(&self, block: Uuid, row: u32, depth: u32) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            let at = state.gap(row);
            let op = if state.is_table_row(index) {
                let table = table::table_of(&state.document, index)?;
                let gap = state.table_gap(table, at)?;
                let from = table::rows_of(&state.document, table).position(|row| row == index)?;
                table::move_row(&state.document, table, from, gap)
            } else {
                let blocks = state.blocks_of(index);
                let depth = state.legal_depth(blocks.clone(), at, depth)?;
                outline::move_to(&state.document, blocks, at, u8::try_from(depth).ok()?)
            };
            state.edit(op);
            None
        })
    }

    /// Adds an empty paragraph below block `block` and its children, and types "/" in it, thus the
    /// slash menu opens.
    pub fn add_below(&self, block: Uuid) -> Change {
        self.change(|state| {
            let index = state.index(block)?;
            // In a table or below it, the new block goes after the whole table.
            let index = table::table_of(&state.document, index).unwrap_or(index);
            let end = state.document.children_end(index);
            let depth = state.document.blocks()[index].depth();
            let id = state.add_paragraph(end, depth);
            state.edit([Op::InsertText {
                block: id,
                at: 0,
                text: "/".to_owned(),
                spans: Default::default(),
            }]);
            state.slash = Some((id, 0));
            Some(Caret::new(end, 1))
        })
    }

    /// Goes to the end of the note, for a tap below the last block. The note gets an empty
    /// paragraph there when its last block is not one.
    pub fn go_to_end(&self) -> Change {
        self.change(|state| {
            let blocks = state.document.blocks();
            let end = blocks.len();
            let last = &blocks[end - 1];
            if last.kind() == BlockKind::Paragraph && last.text().is_empty() && last.depth() == 0 {
                return Some(Caret::new(end - 1, 0));
            }
            state.add_paragraph(end, 0);
            Some(Caret::new(end, 0))
        })
    }

    /// Goes to the start of the text, for Enter in the title.
    pub fn go_to_start(&self) -> Change {
        self.change(|state| Some(Caret::document_start(&state.document)))
    }
}

impl State {
    /// Whether block `index` is one of the selected blocks.
    pub(super) fn is_selected(&self, index: usize) -> bool {
        self.selected_range()
            .is_some_and(|range| range.contains(&index))
    }

    /// Whether block `index` is a row of a table.
    fn is_table_row(&self, index: usize) -> bool {
        self.document.blocks()[index].kind() == BlockKind::TableRow
    }

    /// The index of the block of row `row`, or the end of the note after the last row.
    fn gap(&self, row: u32) -> usize {
        let row = self.rows.get(row as usize);
        row.map_or(self.document.blocks().len(), |row| row.0)
    }

    /// The gap between the rows of table `table` at the block index `at`, or `None` outside of the
    /// table.
    fn table_gap(&self, table: usize, at: usize) -> Option<usize> {
        let in_table = (table + 1..=self.document.children_end(table)).contains(&at);
        let rows = table::rows_of(&self.document, table);
        in_table.then(|| rows.take_while(|&row| row < at).count())
    }

    /// The depth nearest to `depth` that `blocks` can have at the block index `at`.
    fn legal_depth(&self, blocks: Range<usize>, at: usize, depth: u32) -> Option<u32> {
        let legal = outline::drop_depths(&self.document, blocks, at)?;
        Some(depth.clamp((*legal.start()).into(), (*legal.end()).into()))
    }

    /// Adds an empty paragraph at the block index `at`, and returns its id.
    fn add_paragraph(&mut self, at: usize, depth: u8) -> BlockId {
        let id = BlockId::new();
        let block = Block::new(id, String::new()).with_kind(BlockKind::Paragraph, depth);
        self.edit([Op::InsertBlocks {
            after: Some(self.document.blocks()[at - 1].id()),
            blocks: vec![block],
        }]);
        id
    }
}
