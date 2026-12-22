//! What: This file is responsible for the rules that read the tree of the pages. They give the
//! rows that a list of the tree shows, and the pages above a page.
//! Why: each app shows the same rows in the same order for the same open pages. The rules have no
//! SQL, thus the iPhone app can use them.
//! How: methods of `PageTree`. The rows come from one pass over the pages that show, and the pages
//! inside a closed page cost nothing. The pass keeps its own stack, thus a deep tree cannot
//! overflow the stack of the thread.

use std::{collections::HashSet, iter};

use crate::{PageId, PageTree};

/// One row of the list that shows the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeRow {
    /// The page of the row.
    pub id: PageId,
    /// The number of pages above the page: 0 at the top level.
    pub depth: usize,
    /// Whether the page is open and shows the pages inside it, or `None` when it has none.
    pub open: Option<bool>,
}

impl PageTree {
    /// The rows of the tree, from top to bottom, when the pages in `open` are open.
    pub fn rows(&self, open: &HashSet<PageId>) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        // The pages that the pass still has to show, one level of the tree in each item.
        let mut levels = vec![self.children(None).iter()];
        while let Some(level) = levels.last_mut() {
            let Some(&id) = level.next() else {
                levels.pop();
                continue;
            };
            let children = self.children(Some(id));
            let is_open = open.contains(&id);
            rows.push(TreeRow {
                id,
                depth: levels.len() - 1,
                open: (!children.is_empty()).then_some(is_open),
            });
            if is_open {
                levels.push(children.iter());
            }
        }
        rows
    }

    /// The pages above the page `id`, from its parent up to the top level.
    pub fn ancestors(&self, id: PageId) -> impl Iterator<Item = PageId> {
        iter::successors(self.parent(id), |&parent| self.parent(parent))
    }
}
