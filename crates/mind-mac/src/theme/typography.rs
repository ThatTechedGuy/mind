//! What: the text sizes, line heights, and weights of the app.
//! Why: one copy of each value keeps the text of all the views the same and makes a change easy.
//! How: constants. The views take the font family from the main window.

use gpui_kit::{FontWeight, Pixels, px};

/// Small text: section labels and hints.
pub const TEXT_SMALL: Pixels = px(12.);

/// The line height of small text.
pub const LINE_SMALL: Pixels = px(16.);

/// The title of a tab, as in Notion.
pub const TEXT_TAB: Pixels = px(13.);

/// The text of the app frame: the sidebar, menus, and settings.
pub const TEXT_UI: Pixels = px(14.);

/// The line height of a paragraph of small or UI text, such as the preview in the search
/// window.
pub const LINE_UI: Pixels = px(20.);

/// The text of a page.
pub const TEXT_BODY: Pixels = px(16.);

/// The line height of the text of a page.
pub const LINE_BODY: Pixels = px(24.);

/// A heading of a screen, such as "Library".
pub const TEXT_HEADING: Pixels = px(30.);

/// The line height of a heading.
pub const LINE_HEADING: Pixels = px(40.);

/// The title of a page in a preview, smaller than on the page.
pub const TEXT_PREVIEW_TITLE: Pixels = px(24.);

/// The title of a page.
pub const TEXT_TITLE: Pixels = px(40.);

/// The line height of the title of a page.
pub const LINE_TITLE: Pixels = px(48.);

/// The weight of the text of a page.
pub const WEIGHT_REGULAR: FontWeight = FontWeight(450.);

/// The weight of labels and row text.
pub const WEIGHT_MEDIUM: FontWeight = FontWeight(550.);

/// The weight of the title of a page.
pub const WEIGHT_BOLD: FontWeight = FontWeight(750.);
