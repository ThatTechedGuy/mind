//! What: This file is responsible for the rows of the page tree that the sidebars show. It opens
//! and closes a page of the tree.
//! Why: all the windows show the same tree with the same open pages. The rows are made one time
//! for all of them, and not in each frame.
//! How: `mind-core` gives the rows of the open pages. The library keeps them, and asks for them
//! again only when a page opens or closes, or when a page comes into the tree or goes out of it.
//! A rename or a new icon changes no rows. The preferences of this Mac keep the open pages, thus
//! they stay after a restart, and a sync never moves them.

use gpui_kit::Context;
use mind_core::{PageId, PageTree, TreeRow};

use super::Library;
use crate::services::preferences::Preferences;

impl Library {
    /// The rows of the tree, from top to bottom. The pages inside a closed page have no row.
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    /// The index of the row of the note `id`, or `None` when a page above it is closed.
    pub fn row_of(&self, id: PageId) -> Option<usize> {
        self.rows.iter().position(|row| row.id == id)
    }

    /// Opens the note `id` in the tree, or closes it. The pages inside it keep their own state,
    /// thus they show as before when the note opens again.
    pub fn toggle(&mut self, id: PageId, cx: &mut Context<Self>) {
        let open = Preferences::open_pages_mut(cx);
        if !open.remove(&id) {
            open.insert(id);
        }
        Preferences::save(cx);
        self.tree_changed(cx);
    }

    /// Opens each page above the note `id`, thus the note has a row.
    pub(super) fn reveal(&mut self, id: PageId, cx: &mut Context<Self>) {
        let open = Preferences::open_pages_mut(cx);
        let mut opened = false;
        for page in self.tree.ancestors(id) {
            opened |= open.insert(page);
        }
        if opened {
            Preferences::save(cx);
        }
        self.tree_changed(cx);
    }

    /// Shows the tree `tree` from the database in place of the tree now.
    pub(super) fn show_tree(&mut self, tree: PageTree, cx: &mut Context<Self>) {
        self.tree = tree;
        // A page that went, or that has no pages inside it now, is not open. Without this, the
        // preferences would keep its id for ever.
        let tree = &self.tree;
        Preferences::open_pages_mut(cx).retain(|id| !tree.children(Some(*id)).is_empty());
        self.tree_changed(cx);
    }

    /// Makes the rows again, and draws the sidebars again.
    pub(super) fn tree_changed(&mut self, cx: &mut Context<Self>) {
        self.rows = self.tree.rows(Preferences::open_pages(cx));
        cx.notify();
    }
}
