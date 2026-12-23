//! What: This file is responsible for the rows of the page tree and of the favourites that the
//! sidebars show. It opens and closes a page, and moves a page or a favourite to a new place.
//! Why: all the windows show the same tree with the same open pages. The rows are made one time
//! for all of them, and not in each frame.
//! How: `mind-core` gives the rows of the open pages. The library keeps them, and asks for them
//! again only when a page opens or closes, or when a page comes into the tree or goes out of it.
//! A move also changes the rows. A rename or a new icon changes no rows. The preferences of this
//! Mac keep the open pages, thus they stay after a restart, and a sync never moves them. As in
//! Notion, a page opens and closes in each section on its own.

use std::collections::HashSet;

use gpui_kit::{App, Context};
use mind_core::{
    DropSpot, FavouritePlace, FavouriteRows, Page, PageId, PagePlace, PageTree, TreeRow,
};

use super::{Library, LibraryEvent, undo::UndoStep};
use crate::services::preferences::Preferences;

/// A section of the sidebar. A note can have a row in each section, and also in the branches of
/// two favourites, such as a favourite inside another one. Thus a note and its section are one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// The rows of this favourite, under the "Favourites" header: the favourite and the notes
    /// inside it.
    Favourite(PageId),
    /// The rows under the "Private" header: the tree of all the notes.
    Private,
}

/// The pages that are open in `section`, to change them.
fn open_pages(section: Section, cx: &mut App) -> &mut HashSet<PageId> {
    let open = Preferences::open_pages_mut(cx);
    match section {
        Section::Favourite(_) => &mut open.favourites,
        Section::Private => &mut open.private,
    }
}

impl Library {
    /// The rows of the tree, from top to bottom. The pages inside a closed page have no row.
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    /// The rows of the favourites and of the open pages inside them, from top to bottom.
    pub fn favourite_rows(&self) -> &FavouriteRows {
        &self.favourite_rows
    }

    /// The index of the row of the note `id` in the rows of `section`, or `None` when the section
    /// does not show the note, such as when a page above it is closed.
    pub fn row_of(&self, id: PageId, section: Section) -> Option<usize> {
        match section {
            Section::Favourite(favourite) => self.favourite_rows.row_of(favourite, id),
            Section::Private => self.rows.iter().position(|row| row.id == id),
        }
    }

    /// The path of the note `id`, from the top level to the note itself. It is empty when the note
    /// is not in the tree.
    pub fn path(&self, id: PageId) -> Vec<&Page> {
        self.tree.path(id)
    }

    /// Opens the note `id` in `section`, or closes it. The pages inside it keep their own state,
    /// thus they show as before when the note opens again.
    pub fn toggle(&mut self, id: PageId, section: Section, cx: &mut Context<Self>) {
        let open = open_pages(section, cx);
        if !open.remove(&id) {
            open.insert(id);
        }
        Preferences::save(cx);
        self.tree_changed(cx);
    }

    /// Whether a drop of the note `id` at `spot` moves it.
    pub fn can_drop(&self, id: PageId, spot: DropSpot) -> bool {
        self.tree.can_drop(id, spot)
    }

    /// Moves the note `id`, with the notes inside it, to `spot`. The sidebars show the move at once,
    /// and `undo` can take it back. A note that goes into a closed note opens that note, thus the
    /// user sees where it went, as with a new note. A drop that moves nothing writes nothing.
    pub fn move_page(&mut self, id: PageId, spot: DropSpot, cx: &mut Context<Self>) {
        let Some(places) = self.tree.places_after_drop(id, spot) else {
            return;
        };
        let next = self.tree.next(id);
        let places = self.set_places(places, cx);
        self.last_step = Some(UndoStep::Move { id, next, places });
        cx.emit(LibraryEvent::Moved);
        self.reveal(id, Section::Private, cx);
    }

    /// Whether a drop of the favourite `id` in `gap` moves it.
    pub fn can_drop_favourite(&self, id: PageId, gap: usize) -> bool {
        self.tree.can_drop_favourite(id, gap)
    }

    /// Moves the favourite `id` to `gap` in the favourites. Its place in the tree stays. The
    /// sidebars show the move at once, and `undo` can take it back. A drop that moves nothing writes
    /// nothing.
    pub fn move_favourite(&mut self, id: PageId, gap: usize, cx: &mut Context<Self>) {
        let Some(places) = self.tree.favourites_after_drop(id, gap) else {
            return;
        };
        let old = self.set_favourite_places(places, cx);
        self.last_step = Some(UndoStep::MoveFavourite(old));
        cx.emit(LibraryEvent::FavouriteMoved);
        self.tree_changed(cx);
    }

    /// Gives favourites new places in the tree and in the database, and returns their old places.
    /// Call `tree_changed` after it.
    pub(super) fn set_favourite_places(
        &mut self,
        places: Vec<FavouritePlace>,
        cx: &mut Context<Self>,
    ) -> Vec<FavouritePlace> {
        let saved = self.write().set_favourite_places(places.clone());
        self.save(saved, "Mind could not move the favourite", cx);
        self.tree.set_favourite_places(places)
    }

    /// Gives notes new places in the tree and in the database, and returns their old places. Call
    /// `tree_changed` after it.
    pub(super) fn set_places(
        &mut self,
        places: Vec<PagePlace>,
        cx: &mut Context<Self>,
    ) -> Vec<PagePlace> {
        let saved = self.write().set_places(places.clone());
        self.save(saved, "Mind could not move the note", cx);
        self.tree.set_places(places)
    }

    /// Opens each page above the note `id` in `section`, thus the note has a row there. A note that
    /// is not inside the favourite of the section, such as a copy of the favourite, gets its row
    /// under "Private".
    pub(super) fn reveal(&mut self, id: PageId, section: Section, cx: &mut Context<Self>) {
        let mut above: Vec<PageId> = self.tree.ancestors(id).collect();
        let mut shown_in = Section::Private;
        if let Section::Favourite(favourite) = section
            && let Some(top) = above.iter().position(|&page| page == favourite)
        {
            above.truncate(top + 1);
            shown_in = section;
        }
        let open = open_pages(shown_in, cx);
        let mut opened = false;
        for page in above {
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
        let has_pages = |id: &PageId| !tree.children(Some(*id)).is_empty();
        let open = Preferences::open_pages_mut(cx);
        open.private.retain(has_pages);
        open.favourites.retain(has_pages);
        self.tree_changed(cx);
    }

    /// Makes the rows of the two sections again, and draws the sidebars again.
    pub(super) fn tree_changed(&mut self, cx: &mut Context<Self>) {
        let open = Preferences::open_pages(cx);
        self.rows = self.tree.rows(&open.private);
        self.favourite_rows = self.tree.favourite_rows(&open.favourites);
        self.row_changes += 1;
        cx.notify();
    }
}
