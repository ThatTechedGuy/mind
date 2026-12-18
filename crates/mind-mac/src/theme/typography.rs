//! What: This file is responsible for the text sizes, line heights, and weights of the app.
//! Why: one copy of each value keeps the text of all the views the same and makes a change easy.
//! How: constants in rems, as the sizes in `spacing`, thus text follows the zoom. The views take the font family from the main window.

use gpui_kit::{FontWeight, Rems};

use super::dp;

/// Small text: section labels and hints.
pub const TEXT_SMALL: Rems = dp(12.);

/// The line height of small text.
pub const LINE_SMALL: Rems = dp(16.);

/// The title of a tab, as in Notion.
pub const TEXT_TAB: Rems = dp(13.);

/// The text of the app frame: the sidebar, menus, and settings.
pub const TEXT_UI: Rems = dp(14.);

/// The line height of a paragraph of small or UI text, such as the preview in the search
/// window.
pub const LINE_UI: Rems = dp(20.);

/// The text of a page.
pub const TEXT_BODY: Rems = dp(16.);

/// The line height of the text of a page.
pub const LINE_BODY: Rems = dp(24.);

/// The bullet of a list item: 1.5 times the text of a page, as in Notion. At the size of
/// the text, the bullets are too small, and the circle of the second level looks like a dot.
pub const TEXT_BULLET: Rems = dp(24.);

/// The 💡 of a callout. It fits in the 24 px icon box of the design standard.
pub const TEXT_CALLOUT_ICON: Rems = dp(20.);

/// The text of a code block.
pub const TEXT_CODE: Rems = dp(14.);

/// The line height of a code block: 1.5 times its text size.
pub const LINE_CODE: Rems = dp(21.);

/// A heading 1 block of a page.
pub const TEXT_HEADING_1: Rems = dp(30.);

/// The line height of a heading 1 block.
pub const LINE_HEADING_1: Rems = dp(39.);

/// A heading 2 block of a page.
pub const TEXT_HEADING_2: Rems = dp(24.);

/// The line height of a heading 2 block.
pub const LINE_HEADING_2: Rems = dp(31.2);

/// A heading 3 block of a page.
pub const TEXT_HEADING_3: Rems = dp(20.);

/// The line height of a heading 3 block.
pub const LINE_HEADING_3: Rems = dp(26.);

/// A heading 4 block of a page.
pub const TEXT_HEADING_4: Rems = dp(18.);

/// The line height of a heading 4 block.
pub const LINE_HEADING_4: Rems = dp(23.4);

/// A heading of a screen, such as "Library".
pub const TEXT_HEADING: Rems = dp(30.);

/// The line height of a heading.
pub const LINE_HEADING: Rems = dp(40.);

/// The title of a page in a preview, smaller than on the page.
pub const TEXT_PREVIEW_TITLE: Rems = dp(24.);

/// The title of a page.
pub const TEXT_TITLE: Rems = dp(40.);

/// The line height of the title of a page.
pub const LINE_TITLE: Rems = dp(48.);

/// The weight of the text of a page.
pub const WEIGHT_REGULAR: FontWeight = FontWeight(450.);

/// The weight of labels and row text.
pub const WEIGHT_MEDIUM: FontWeight = FontWeight(550.);

/// The weight of the heading blocks of a page.
pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight(650.);

/// The weight of the title of a page.
pub const WEIGHT_BOLD: FontWeight = FontWeight(750.);
