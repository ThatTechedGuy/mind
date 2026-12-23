//! What: This file is responsible for the sidebar of the iPhone app: the rows of the tree and of
//! the favourites, their moves, the move to the Trash, and the Undo of the last of these steps.
//! Why: the rules of a drop and of the order of the notes are in `mind-core`. Each move of a
//! finger that drags a note asks for a place, thus the tree is in the memory.
//! How: `Library` keeps the tree of the last load. Each change writes to the database and then loads
//! the tree again. A load that answers after a newer one is dropped. A drop comes as a place in the
//! rows, in heights of a row, and the core tells what it means. Each step keeps the old state that
//! the core gave back, thus Undo puts back the exact old state.

use boltffi::*;
use mind_core::{DropSpot, FavouritePlace, PageId, PagePlace, PageTree, TreeRow};
use uuid::Uuid;

use crate::{MindError, Note, Store, lock};

/// The tree of the last load, and the last step that Undo takes back.
#[derive(Default)]
pub(crate) struct Library {
    tree: PageTree,
    /// The number of loads that started, and the number of the load that gave `tree`.
    loads: (u64, u64),
    pub(crate) step: Option<Step>,
}

/// A step on the tree, with the state from before it.
#[derive(Clone)]
pub(crate) enum Step {
    /// The notes went to the Trash.
    Trash(Vec<PageId>),
    /// Notes moved. These are their old places.
    Move(Vec<PagePlace>),
    /// Favourites moved. These are their old places.
    MoveFavourite(Vec<FavouritePlace>),
}

/// One row of the sidebar.
#[data]
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarRow {
    /// The note.
    pub note: Note,
    /// The number of notes above the note in the list: 0 at the top level.
    pub depth: u32,
    /// Whether the note shows the notes inside it, or `nil` when it has none.
    pub open: Option<bool>,
}

/// What a drop does, on the tree or on the favourites.
#[data]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropPlace {
    /// Into the note of the row `row`.
    Inside {
        /// The index of the row.
        row: u32,
    },
    /// Between two rows.
    Line {
        /// The index of the row below the line. It is the number of rows for a line at the end.
        row: u32,
        /// The number of notes above the note after the drop.
        depth: u32,
    },
}

/// The ids of the core for `ids`.
pub(crate) fn page_ids<T: FromIterator<PageId>>(ids: Vec<Uuid>) -> T {
    ids.into_iter().map(PageId::from).collect()
}

impl Library {
    /// The rows of Swift for `rows`.
    fn rows(&self, rows: &[TreeRow]) -> Vec<SidebarRow> {
        let row = |row: &TreeRow| {
            Some(SidebarRow {
                note: self.tree.page(row.id)?.into(),
                depth: row.depth as u32,
                open: row.open,
            })
        };
        rows.iter().filter_map(row).collect()
    }
}

#[export]
impl Store {
    /// Loads the tree from the database. The rows then show it.
    pub async fn load_library(&self) -> Result<(), MindError> {
        // The lock also covers the ask, thus the loads have the order of their numbers.
        let (load, tree) = {
            let mut library = lock(&self.library);
            library.loads.0 += 1;
            (library.loads.0, self.pages.tree())
        };
        let tree = tree.await?;
        let mut library = lock(&self.library);
        if load > library.loads.1 {
            library.loads.1 = load;
            library.tree = tree;
        }
        Ok(())
    }

    /// The rows of all the notes, when the notes `open` are open.
    pub fn tree_rows(&self, open: Vec<Uuid>) -> Vec<SidebarRow> {
        let library = lock(&self.library);
        library.rows(&library.tree.rows(&page_ids(open)))
    }

    /// The rows of the favourites, when the notes `open` are open.
    pub fn favourite_rows(&self, open: Vec<Uuid>) -> Vec<SidebarRow> {
        let library = lock(&self.library);
        library.rows(library.tree.favourite_rows(&page_ids(open)).rows())
    }

    /// The note `id`, or `nil` when it is not in the tree, such as in the Trash.
    pub fn note(&self, id: Uuid) -> Option<Note> {
        lock(&self.library).tree.page(id.into()).map(Note::from)
    }

    /// The rows of the database `id`, in the order of the tree. The sidebar does not show them.
    pub fn database_rows(&self, id: Uuid) -> Vec<Note> {
        let library = lock(&self.library);
        let rows = library.tree.children(Some(id.into())).iter();
        rows.filter_map(|&row| library.tree.page(row).map(Note::from))
            .collect()
    }

    /// The path of the note `id`: the note at the top level first, and the note itself last.
    pub fn path(&self, id: Uuid) -> Vec<Note> {
        let library = lock(&self.library);
        let path = library.tree.path(id.into());
        path.into_iter().map(Note::from).collect()
    }

    /// The place of a drop of the note `id` at `y` from the top of the rows of the tree, in heights
    /// of a row. A `y` below the last row is the end of the top level. `nil` for a drop that moves
    /// nothing.
    pub fn drop_place(&self, id: Uuid, open: Vec<Uuid>, y: f32) -> Option<DropPlace> {
        let library = lock(&self.library);
        let rows = library.tree.rows(&page_ids(open));
        let spot = DropSpot::at(&rows, y);
        let row = (y.max(0.) as usize).min(rows.len()) as u32;
        let drops = library.tree.can_drop(id.into(), spot);
        drops.then(|| match spot.line_depth() {
            Some(depth) => DropPlace::Line {
                row: row + u32::from(matches!(spot, DropSpot::Below(_))),
                depth: depth as u32,
            },
            None => DropPlace::Inside { row },
        })
    }

    /// The place of a drop of the favourite `id` at `y` from the top of the rows of the favourites,
    /// in heights of a row. `nil` for a drop that moves nothing.
    pub fn favourite_drop_place(&self, id: Uuid, open: Vec<Uuid>, y: f32) -> Option<DropPlace> {
        let library = lock(&self.library);
        let rows = library.tree.favourite_rows(&page_ids(open));
        let gap = rows.gap_at(y);
        let drops = library.tree.can_drop_favourite(id.into(), gap);
        drops.then(|| DropPlace::Line {
            row: rows.gap_row(gap) as u32,
            depth: 0,
        })
    }

    /// Moves the note `id` with the notes inside it, for a drop at `y` on the rows of the tree.
    /// Returns false for a drop that moves nothing.
    pub async fn move_note(&self, id: Uuid, open: Vec<Uuid>, y: f32) -> Result<bool, MindError> {
        let (places, old) = {
            let mut library = lock(&self.library);
            let spot = DropSpot::at(&library.tree.rows(&page_ids(open)), y);
            let Some(places) = library.tree.places_after_drop(id.into(), spot) else {
                return Ok(false);
            };
            (places.clone(), library.tree.set_places(places))
        };
        self.step(self.pages.set_places(places), Step::Move(old))
            .await?;
        Ok(true)
    }

    /// Moves the favourite `id`, for a drop at `y` on the rows of the favourites.
    /// Returns false for a drop that moves nothing.
    pub async fn move_favourite(
        &self,
        id: Uuid,
        open: Vec<Uuid>,
        y: f32,
    ) -> Result<bool, MindError> {
        let (places, old) = {
            let mut library = lock(&self.library);
            let gap = library.tree.favourite_rows(&page_ids(open)).gap_at(y);
            let Some(places) = library.tree.favourites_after_drop(id.into(), gap) else {
                return Ok(false);
            };
            (places.clone(), library.tree.set_favourite_places(places))
        };
        self.step(
            self.pages.set_favourite_places(places),
            Step::MoveFavourite(old),
        )
        .await?;
        Ok(true)
    }

    /// Moves the notes `ids` to the Trash, with the notes inside them. Returns all the notes that
    /// went.
    pub async fn trash(&self, ids: Vec<Uuid>) -> Result<Vec<Uuid>, MindError> {
        let gone = self.pages.trash(page_ids(ids)).await?;
        // A second tap finds the notes gone, and must not take away the Undo of the first one.
        if !gone.is_empty() {
            lock(&self.library).step = Some(Step::Trash(gone.clone()));
        }
        self.load_library().await?;
        Ok(gone.into_iter().map(Into::into).collect())
    }

    /// Whether there is a step to take back.
    pub fn can_undo_step(&self) -> bool {
        lock(&self.library).step.is_some()
    }

    /// Takes back the last move or the last move to the Trash. A failure keeps the step, thus the
    /// user can try again.
    pub async fn undo_step(&self) -> Result<(), MindError> {
        let Some(step) = lock(&self.library).step.clone() else {
            return Ok(());
        };
        match step {
            Step::Trash(ids) => self.pages.restore(ids).await.map(drop),
            Step::Move(places) => self.pages.set_places(places).await,
            Step::MoveFavourite(places) => self.pages.set_favourite_places(places).await,
        }?;
        lock(&self.library).step = None;
        self.load_library().await
    }
}

impl Store {
    /// Waits for `write`, keeps `step` for Undo, and loads the tree again. After a failure, the
    /// load gives the tree its old places back.
    async fn step(
        &self,
        write: impl Future<Output = mind_core::Result<()>>,
        step: Step,
    ) -> Result<(), MindError> {
        let written = write.await;
        if written.is_ok() {
            lock(&self.library).step = Some(step);
        }
        self.load_library().await?;
        Ok(written?)
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use futures_executor::block_on;
    use uuid::Uuid;

    use crate::{DropPlace, Store};

    /// A drop on the middle of a row puts the note inside it, and Undo puts it back. The same for a
    /// move to the Trash, which also takes the notes inside.
    #[test]
    fn undo_puts_the_tree_back_after_a_move_and_after_the_trash() {
        let folder = env::temp_dir().join(format!("mind-ffi-{}", Uuid::now_v7()));
        let store = Store::open(folder.join("mind.db").to_str().unwrap()).unwrap();
        let first = block_on(store.create(None)).unwrap().id;
        let second = block_on(store.create(None)).unwrap().id;
        let third = block_on(store.create(None)).unwrap().id;
        let open = vec![first, second, third];
        let rows = || -> Vec<(Uuid, u32)> {
            let rows = store.tree_rows(open.clone());
            rows.iter().map(|row| (row.note.id, row.depth)).collect()
        };
        let flat = [(first, 0), (second, 0), (third, 0)];
        assert_eq!(rows(), flat);

        assert_eq!(store.drop_place(first, open.clone(), 0.5), None);
        let inside = store.drop_place(third, open.clone(), 0.5);
        assert_eq!(inside, Some(DropPlace::Inside { row: 0 }));
        let line = |id, y| match store.drop_place(id, open.clone(), y) {
            Some(DropPlace::Line { row, depth }) => Some((row, depth)),
            _ => None,
        };
        assert_eq!(line(third, 0.1), Some((0, 0)));
        assert_eq!(line(first, 1.9), Some((2, 0)));
        block_on(store.move_note(third, open.clone(), 0.5)).unwrap();
        let nested = [(first, 0), (third, 1), (second, 0)];
        assert_eq!(rows(), nested);
        assert_eq!(line(second, 1.9), Some((2, 1)));
        // Below the last row, a note goes to the end of the top level.
        assert_eq!(line(third, 7.), Some((3, 0)));
        block_on(store.undo_step()).unwrap();
        assert_eq!(rows(), flat);

        block_on(store.move_note(third, open.clone(), 0.5)).unwrap();
        let mut gone = block_on(store.trash(vec![first])).unwrap();
        gone.sort();
        assert_eq!(gone, [first, third]);
        assert_eq!(rows(), [(second, 0)]);
        // A second tap, a new note, and a new favourite do not take the Undo away.
        assert!(block_on(store.trash(vec![first])).unwrap().is_empty());
        let new = block_on(store.create(None)).unwrap().id;
        block_on(store.set_favourites(vec![second], true)).unwrap();
        block_on(store.undo_step()).unwrap();
        assert_eq!(rows().len(), 4);
        block_on(store.trash(vec![new])).unwrap();
        assert_eq!(rows(), nested);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The line of a dragged favourite is where the drop puts it, also over the notes inside an open
    /// favourite.
    #[test]
    fn the_line_of_a_favourite_shows_where_it_goes() {
        let folder = env::temp_dir().join(format!("mind-ffi-{}", Uuid::now_v7()));
        let store = Store::open(folder.join("mind.db").to_str().unwrap()).unwrap();
        let first = block_on(store.create(None)).unwrap().id;
        let inside = [(); 3].map(|()| block_on(store.create(Some(first))).unwrap().id);
        let second = block_on(store.create(None)).unwrap().id;
        block_on(store.set_favourites(vec![first], true)).unwrap();
        block_on(store.set_favourites(vec![second], true)).unwrap();
        let open = vec![first];
        let rows = || -> Vec<Uuid> {
            let rows = store.favourite_rows(open.clone());
            rows.iter().map(|row| row.note.id).collect()
        };
        let [a, b, c] = inside;
        assert_eq!(rows(), [first, a, b, c, second]);

        let line = |id, y| match store.favourite_drop_place(id, open.clone(), y) {
            Some(DropPlace::Line { row, depth: 0 }) => Some(row),
            _ => None,
        };
        assert_eq!(line(first, 4.9), Some(5));
        // Below the middle of the open favourite, the drop leaves the second one in its place.
        assert_eq!(line(second, 2.1), None);
        // A note inside a favourite is not a favourite.
        assert_eq!(line(a, 4.9), None);
        assert_eq!(line(second, 1.2), Some(0));
        assert!(block_on(store.move_favourite(second, open.clone(), 1.2)).unwrap());
        assert_eq!(rows(), [second, first, a, b, c]);
        fs::remove_dir_all(folder).unwrap();
    }
}
