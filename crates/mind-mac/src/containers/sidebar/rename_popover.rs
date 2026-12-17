//! What: This file is responsible for the rename popover of a row in the sidebar. "Rename" in the
//! menu of the row opens it.
//! Why: as in Notion, "Rename" changes the title and the icon of the note in one place.
//! How: the popover is the one that the Library also shows: see `containers::rename_popover`.
//! The sidebar keeps it with the section of its row, because a favourite note has two rows.

use gpui_kit::{AnyElement, Context, Window};
use mind_core::PageId;

use super::{Section, Sidebar};
use crate::containers::rename_popover::OpenRenamePopover;

/// The open rename popover of one row: the note and the section of the row.
pub(super) type RowRenamePopover = OpenRenamePopover<(PageId, Section)>;

impl Sidebar {
    /// Opens the rename popover under the row of the note `id` in `section`, with all the title
    /// selected.
    pub(super) fn open_rename_popover(
        &mut self,
        id: PageId,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rename = None;
        self.popover = OpenRenamePopover::new(
            (id, section),
            id,
            &self.library,
            |sidebar: &mut Self| &mut sidebar.popover,
            window,
            cx,
        );
        cx.notify();
    }

    /// Returns `row`, the row at `index` in `section` of the note `id`. When the popover of
    /// this row is open, the row comes wrapped in the popover, which shows under it.
    pub(super) fn with_rename_popover(
        &self,
        row: AnyElement,
        index: usize,
        id: PageId,
        section: Section,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self
            .popover
            .as_ref()
            .filter(|popover| popover.key == (id, section))
        {
            Some(open) => open.wrap(row, ("rename-popover", index as u64), cx),
            None => row,
        }
    }
}
