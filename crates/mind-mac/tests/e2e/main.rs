//! What: This file is responsible for the end-to-end tests of the Mac app. It is the root of the
//! test modules.
//! Why: each test does what the user does, thus a pass means that the feature works.
//! How: each test opens the full app in a window with no screen, sends real clicks and keys,
//! and examines the window and the files. All the tests are one program, thus it builds fast.

mod accents;
mod artifact_full_view;
mod artifact_internet;
mod artifacts;
mod back_forward;
mod block_drag;
mod block_handle;
mod block_kinds;
mod block_select;
mod block_shortcuts;
mod breadcrumb;
mod callouts;
mod caret;
mod clipboard;
mod code_blocks;
mod colour_menu;
mod database_cells;
mod database_fields;
mod database_values;
mod databases;
mod editor;
mod favourites;
mod format_toolbar;
mod images;
mod library_rows;
mod library_screen;
mod links;
mod main_window;
mod nesting;
mod page_branch;
mod page_drag;
mod page_tree;
mod paragraphs;
mod rename;
mod rename_popover;
mod row_menu;
mod scroll_fades;
mod search_window;
mod selection;
mod settings;
mod shortcuts;
mod side_peek;
mod sidebar;
mod slash_menu;
mod slow_writes;
mod small_window;
mod style_keys;
mod styles;
mod support;
mod tab_blocks;
mod table_cells;
mod table_drag;
mod table_menu;
mod table_moves;
mod table_sort;
mod table_widths;
mod tables;
mod tabs;
mod toggle_headings;
mod toggles;
mod typing;
mod undo;
