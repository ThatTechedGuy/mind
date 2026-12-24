//! What: This file is responsible for the rules of the keys and the commands. A rule tells
//! which ops a key or a command gives.
//! Why: as in Notion, Enter ends a list, "# " makes a heading, and ⌘B toggles bold. The Mac app
//! and the iPhone app must give the same result, thus the rules are here and not in a view.
//! How: each function reads the document and a place in it, and gives the ops and the caret
//! after them. `artifact` holds the policy of the page of an HTML artifact, `block_keys` holds
//! Enter and Backspace, `find` the text that ⌘F finds, `fold` the blocks that a closed toggle
//! hides, `merge` the changes of two programs to one page, `outline` the depth of the blocks, `page_links` the links to pages, `pictures` the place
//! of a new picture, `replace` puts another text in a page, `shortcut` the typed shortcuts, `table` the
//! rules of a table, `tabs` the ops of a tabs block, and `format` the style commands. This is the top
//! layer: it uses `cursor` and `model`.

pub mod artifact;
pub mod block_keys;
pub mod find;
pub mod fold;
pub mod format;
pub mod merge;
pub mod outline;
pub mod page_links;
pub mod pictures;
pub mod replace;
pub mod shortcut;
pub mod table;
pub mod tabs;
