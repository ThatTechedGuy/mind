//! What: This file is responsible for the SQL of the larger calls of the pages service. The
//! calls are the search, and the load and the save of the blocks. It also changes the styles
//! and the values of the kind of a block into bytes for the database.
//! Why: these calls need much more code than the other calls, thus each has its own file, and
//! `service.rs` stays short.
//! How: `search` and `blocks` add their methods to `PagesService` with their own `impl` blocks.
//! `service.rs` uses `blocks::load`. `styles` gives the bytes of the `styles` column, and
//! `kind_data` the bytes of the `data` column. These files use `model` and `rules`.

pub(super) mod blocks;
mod kind_data;
mod search;
mod styles;
