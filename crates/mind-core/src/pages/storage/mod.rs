//! What: This file is responsible for the SQL of the larger calls of the pages service. The
//! calls are the search, the load and the save of the blocks, the links between the pages, the
//! places of the pages in the tree and in the favourites, and the moves to and from the Trash. It
//! also reads a page from its row, and changes the styles and the values of the kind of a block into
//! bytes for the database.
//! Why: these calls need much more code than the other calls, thus each has its own file, and
//! `service.rs` stays short.
//! How: `search`, `blocks`, `links`, `tree`, and `trash` add their methods to `PagesService` with
//! their own `impl` blocks. `service.rs` uses `blocks::load`, and the places of a new page and of a
//! copy from `tree`. `page_row` reads a page. `styles` gives the bytes of the `styles` column, and
//! `kind_data` the bytes of the `data` column. These files use `model` and `rules`.

#[cfg(test)]
mod block_tests;
pub(crate) mod blocks;
mod kind_data;
mod links;
pub(super) mod page_row;
mod search;
pub(super) mod styles;
pub(crate) mod trash;
pub(crate) mod tree;
