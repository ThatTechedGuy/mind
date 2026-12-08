//! What: the sizes of the app: the spacing scale, the widths and heights of its parts, and the
//! corner radii.
//! Why: one copy of each size keeps the edges of all the parts in line and makes a change easy.
//! How: constants in pixels. Each padding, margin, gap, and offset of the app is one of them.

use gpui_kit::{Pixels, px};

/// The default width of the sidebar, and the narrowest that a drag of its edge makes it.
pub const SIDEBAR_WIDTH: Pixels = px(240.);

/// The widest that a drag of its edge makes the sidebar.
pub const SIDEBAR_MAX_WIDTH: Pixels = px(480.);

/// The left edge of the button that hides and shows the sidebar: 8 px to the right of the
/// window buttons of macOS, which end at 68 px.
pub const SIDEBAR_BUTTON_X: Pixels = px(76.);

/// The width at the left of the tab bar that the window buttons and the sidebar button take.
/// When the sidebar is hidden, the tabs start after it.
pub const WINDOW_CONTROLS_WIDTH: Pixels = px(76. + 24. + 8.);

/// The height of the bar above a note, and of the other bars at the top of a panel.
pub const TOP_BAR_HEIGHT: Pixels = px(44.);

/// The height of the row of tabs at the top of the window, as in Notion. The window buttons
/// sit in it.
pub const TAB_BAR_HEIGHT: Pixels = px(36.);

/// The narrowest that a tab gets. When more tabs do not fit, the row scrolls.
pub const TAB_MIN_WIDTH: Pixels = px(36.);

/// The widest that a tab gets.
pub const TAB_MAX_WIDTH: Pixels = px(200.);

/// The narrowest inactive tab that has a × button. As in Notion, a narrower tab has no ×, thus
/// a click near its start does not close it by accident. The active tab always has a ×.
pub const TAB_CLOSE_MIN_WIDTH: Pixels = px(52.);

/// The size of a button with only an icon in the tab bar, such as +.
pub const TAB_BAR_BUTTON: Pixels = px(24.);

// The spacing scale. Each padding, margin, gap, and offset of the app is one of these values,
// thus the edges of all the parts line up. `SPACE` is the unit. The other steps are halves
// and doubles of it, and 12 px between them.

/// 2 px: between the rows of one list, and between the blocks of a page.
pub const SPACE_2XS: Pixels = px(2.);

/// 4 px: between the lines of one group, and between an icon and a short label.
pub const SPACE_XS: Pixels = px(4.);

/// 8 px, the unit: around and between the tabs, buttons, and rows, and between the edge of a
/// row or a tab and its text.
pub const SPACE: Pixels = px(8.);

/// 12 px: the inner edge of a pill, and the space between a title and the rows below it.
pub const SPACE_M: Pixels = px(12.);

/// 16 px: between the parts of a screen, such as a title, the tabs, and a table.
pub const SPACE_L: Pixels = px(16.);

/// 24 px: above a group of settings, and around the content of a panel.
pub const SPACE_XL: Pixels = px(24.);

/// 48 px: the margin around a full screen, such as the Library or a settings tab.
pub const SPACE_2XL: Pixels = px(48.);

/// The width of a border or a divider line.
pub const BORDER: Pixels = px(1.);

/// The space between the edge of a box with a border, such as a tab, a field, or a button, and
/// its text: `SPACE` less `BORDER`. With the border, the text is one space in, as in a row with
/// no border.
pub const SPACE_IN_BORDER: Pixels = px(8. - 1.);

/// The height of the tabs, the small buttons, the pills, and the text inputs.
pub const CONTROL_HEIGHT: Pixels = px(28.);

/// The height of a row of a table, and of its header.
pub const TABLE_ROW_HEIGHT: Pixels = px(32.);

/// The size of an icon.
pub const ICON_SIZE: Pixels = px(16.);

/// The size of a button with only an icon in a row or a tab, such as × or +.
pub const ICON_BUTTON: Pixels = px(20.);

/// The width of a menu.
pub const MENU_WIDTH: Pixels = px(220.);

/// The width of a menu with longer text, such as the menu of a note with its word count.
pub const MENU_WIDTH_WIDE: Pixels = px(240.);

/// The width of a modal panel, such as the settings and the search window. In a small window,
/// the panel gets narrower.
pub const MODAL_WIDTH: Pixels = px(880.);

/// The height of a modal panel. In a small window, the panel gets shorter.
pub const MODAL_HEIGHT: Pixels = px(560.);

/// The widest that the content of a full screen gets, such as a page or the Library.
pub const PAGE_WIDTH: Pixels = px(900.);

/// The height of a row in a list, such as the sidebar or the settings tabs.
pub const ROW_HEIGHT: Pixels = px(30.);

/// The corner radius of rows, buttons, and other small controls.
pub const RADIUS_SMALL: Pixels = px(6.);

/// The corner radius of modals, menus, and cards.
pub const RADIUS_LARGE: Pixels = px(10.);

/// The corner radius of a pill: as round as its height allows.
pub const RADIUS_FULL: Pixels = px(9999.);

/// The widest that the text of a page gets: 900 px less 96 px of padding at each side.
pub const PAGE_TEXT_WIDTH: Pixels = px(708.);

/// The smallest space at each side of the text of a page, in a narrow window.
pub const PAGE_MIN_SIDE_PADDING: Pixels = px(20.);

/// The space between the top bar and the title of a page: the space above the page header,
/// and the top padding of the title.
pub const PAGE_TITLE_TOP: Pixels = px(102. + 20.);

/// The space above and below the text of a block.
pub const BLOCK_PADDING_Y: Pixels = px(3.);

/// The space at each side of the text of a block.
pub const BLOCK_PADDING_X: Pixels = px(2.);

/// The space between two blocks.
pub const BLOCK_GAP: Pixels = px(2.);
