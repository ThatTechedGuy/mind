//! What: This file is responsible for the sizes of the app. They are the spacing scale, the widths
//! and heights of its parts, and the corner radii.
//! Why: one copy of each size keeps the edges of all the parts in line and makes a change easy.
//! How: constants. Each padding, margin, gap, and offset of the app is one of them. A size is
//! in rems, written as its pixels at 100% zoom with `dp`. A rem is 16 px at 100%, and the main
//! window sets it from the zoom, thus ⌘+ and ⌘− make all of the app bigger or smaller. Only the
//! sizes of the window and the place of its macOS buttons are in pixels, because macOS does not
//! zoom them.

use gpui_kit::{Pixels, Point, Rems, Size, point, px, rems, size};

/// The size of a rem at 100% zoom.
pub const REM_SIZE: Pixels = px(16.);

/// The zoom levels of ⌘+ and ⌘−, as in a browser. 1.0 is 100%. The largest level keeps the
/// sidebar and a note side by side in the smallest window.
pub const ZOOM_LEVELS: [f32; 7] = [0.8, 0.9, 1., 1.1, 1.25, 1.4, 1.5];

/// Returns the size that is `pixels` at 100% zoom, as rems, thus it follows the zoom.
pub const fn dp(pixels: f32) -> Rems {
    rems(pixels / 16.)
}

/// The default width of the sidebar, and the narrowest that a drag of its edge makes it.
pub const SIDEBAR_WIDTH: Rems = dp(240.);

/// The widest that a drag of its edge makes the sidebar.
pub const SIDEBAR_MAX_WIDTH: Rems = dp(480.);

/// The left edge of the button that hides and shows the sidebar: 8 px to the right of the
/// window buttons of macOS, which end at 68 px. macOS does not zoom its buttons, thus this is in
/// pixels.
pub const SIDEBAR_BUTTON_X: Pixels = px(76.);

/// The width at the left of the tab bar that the sidebar button and the space after it take,
/// after `SIDEBAR_BUTTON_X`. When the sidebar is hidden, the tabs start after them.
pub const SIDEBAR_BUTTON_SPACE: Rems = dp(24. + 8.);

/// The height of the bar above a note, and of the other bars at the top of a panel.
pub const TOP_BAR_HEIGHT: Rems = dp(44.);

/// The height of the row of tabs at the top of the window, as in Notion. The window buttons
/// sit in it.
pub const TAB_BAR_HEIGHT: Rems = dp(36.);

/// The narrowest that a tab gets. When more tabs do not fit, the row scrolls.
pub const TAB_MIN_WIDTH: Rems = dp(36.);

/// The widest that a tab gets.
pub const TAB_MAX_WIDTH: Rems = dp(200.);

/// The narrowest inactive tab that has a × button. As in Notion, a narrower tab has no ×, thus
/// a click near its start does not close it by accident. The active tab always has a ×.
pub const TAB_CLOSE_MIN_WIDTH: Rems = dp(52.);

/// The size of a button with only an icon in the tab bar, such as +.
pub const TAB_BAR_BUTTON: Rems = dp(24.);

// The spacing scale. Each padding, margin, gap, and offset of the app is one of these values,
// thus the edges of all the parts line up. `SPACE` is the unit. The other steps are halves
// and doubles of it, and 12 px between them.

/// 0 px: no space, such as above and below a block that is not a heading.
pub const SPACE_NONE: Rems = dp(0.);

/// 2 px: between the rows of one list, and between the blocks of a page.
pub const SPACE_2XS: Rems = dp(2.);

/// 4 px: between the lines of one group, and between an icon and a short label.
pub const SPACE_XS: Rems = dp(4.);

/// 8 px, the unit: around and between the tabs, buttons, and rows, and between the edge of a
/// row or a tab and its text.
pub const SPACE: Rems = dp(8.);

/// 12 px: the inner edge of a pill, and the space between a title and the rows below it.
pub const SPACE_M: Rems = dp(12.);

/// 16 px: between the parts of a screen, such as a title, the tabs, and a table.
pub const SPACE_L: Rems = dp(16.);

/// 24 px: above a group of settings, and around the content of a panel.
pub const SPACE_XL: Rems = dp(24.);

/// 48 px: the margin around a full screen, such as the Library or a settings tab.
pub const SPACE_2XL: Rems = dp(48.);

/// The width of the caret in the text of a note.
pub const CARET_WIDTH: Rems = dp(2.);

/// The width of a border or a divider line, and of the underline of the marked text.
pub const BORDER: Rems = dp(1.);

/// The width of the line under the active tab of a picker, such as "Emoji" in the icon picker.
pub const TAB_UNDERLINE: Rems = dp(2.);

/// The space between the edge of a box with a border, such as a tab, a field, or a button, and
/// its text: `SPACE` less `BORDER`. With the border, the text is one space in, as in a row with
/// no border.
pub const SPACE_IN_BORDER: Rems = dp(8. - 1.);

/// The height of the tabs, the small buttons, the pills, and the text inputs.
pub const CONTROL_HEIGHT: Rems = dp(28.);

/// The height of a row of a table, and of its header.
pub const TABLE_ROW_HEIGHT: Rems = dp(32.);

/// The size of an icon.
pub const ICON_SIZE: Rems = dp(16.);

/// The size of a button with only an icon in a row or a tab, such as × or +.
pub const ICON_BUTTON: Rems = dp(20.);

/// The width of a menu.
pub const MENU_WIDTH: Rems = dp(220.);

/// The width of a menu with longer text, such as the menu of a note with its word count.
pub const MENU_WIDTH_WIDE: Rems = dp(240.);

/// The width of a modal panel, such as the settings and the search window. In a small window,
/// the panel gets narrower.
pub const MODAL_WIDTH: Rems = dp(880.);

/// The height of a modal panel. In a small window, the panel gets shorter.
pub const MODAL_HEIGHT: Rems = dp(560.);

/// The widest that the content of a full screen gets, such as a page or the Library.
pub const PAGE_WIDTH: Rems = dp(900.);

/// The height of a row in a list, such as the sidebar or the settings tabs.
pub const ROW_HEIGHT: Rems = dp(30.);

/// The indent of a row of the page tree in the sidebar for each page above it, as in Notion.
pub const TREE_INDENT: Rems = dp(8.);

/// The number of levels that have an indent. A deeper row has the indent of this level, thus its
/// title keeps some width in the narrowest sidebar.
pub const TREE_INDENT_LEVELS: usize = 8;

/// The corner radius of rows, buttons, and other small controls.
pub const RADIUS_SMALL: Rems = dp(6.);

/// The corner radius of modals, menus, and cards.
pub const RADIUS_LARGE: Rems = dp(10.);

/// The corner radius of a pill: as round as its height allows.
pub const RADIUS_FULL: Rems = dp(9999.);

/// The radius of a checkbox. It is 16 px wide, thus `RADIUS_SMALL` makes it look round.
pub const RADIUS_CHECKBOX: Rems = dp(3.);

/// The widest that the text of a page gets: 900 px less 96 px of padding at each side.
pub const PAGE_TEXT_WIDTH: Rems = dp(708.);

/// The smallest space at each side of the text of a page, in a narrow window. The block handle
/// sits in it: the add button, the drag handle, and 2 px of space.
pub const PAGE_MIN_SIDE_PADDING: Rems = dp(24. + 18. + 2.);

/// The space between the top bar and the title of a page: the space above the page header,
/// and the top padding of the title.
pub const PAGE_TITLE_TOP: Rems = dp(102. + 20.);

/// The space above and below the text of a block.
pub const BLOCK_PADDING_Y: Rems = dp(3.);

/// The space at each side of the text of a block.
pub const BLOCK_PADDING_X: Rems = dp(2.);

/// The space between two blocks.
pub const BLOCK_GAP: Rems = dp(2.);

/// The indent of a block for each level of its depth: 1.5em of the body text.
pub const BLOCK_INDENT: Rems = dp(24.);

/// The width of the marker at the left of a list item or a to-do: the bullet, the number, or
/// the checkbox.
pub const BLOCK_MARKER_WIDTH: Rems = dp(24.);

/// The size of the chevron of a toggle, in the centre of its marker box.
pub const CHEVRON_SIZE: Rems = dp(12.);

/// The size of the add button of the block handle.
pub const BLOCK_ADD_SIZE: Rems = dp(24.);

/// The width of the drag handle of a block. It is as high as the add button.
pub const BLOCK_HANDLE_WIDTH: Rems = dp(18.);

/// The size of the icons of the block handle.
pub const BLOCK_HANDLE_ICON: Rems = dp(14.);

/// The thickness of the line that shows where a dragged block goes.
pub const BLOCK_DROP_LINE: Rems = dp(3.);

/// The band at the top and the bottom of a page where a dragged block scrolls the page.
pub const DRAG_SCROLL_EDGE: Rems = dp(48.);

/// The most that a drag at the edge scrolls the page in one frame.
pub const DRAG_SCROLL_STEP: Rems = dp(12.);

/// The corner radius of the buttons of the block handle.
pub const RADIUS_HANDLE: Rems = dp(4.);

/// The width of the bar at the left of a block that an assistant changed, or of a line with both versions of
/// the same words.
pub const CHANGE_BAR_WIDTH: Rems = dp(2.);

/// The size of the dot on the sync icon when changes met.
pub const MET_DOT: Rems = dp(6.);

/// The width of the line at the left of a quote.
pub const QUOTE_LINE_WIDTH: Rems = dp(3.);

/// The space between the line of a quote and its text.
pub const QUOTE_PADDING: Rems = dp(14.);

/// The space above a heading 1 block.
pub const HEADING_1_TOP: Rems = dp(32.);

/// The space above a heading 2 block.
pub const HEADING_2_TOP: Rems = dp(22.);

/// The space above a heading 3 or heading 4 block.
pub const HEADING_3_TOP: Rems = dp(16.);

/// The padding of a code block, as in the design standard.
pub const CODE_PADDING: Rems = dp(16.);

/// The padding above the text of a code block, with space for the button of its language.
pub const CODE_PADDING_TOP: Rems = dp(36.);

/// The padding of a callout, as in the design standard.
pub const CALLOUT_PADDING: Rems = dp(16.);

/// The padding of a callout on the side of its icon.
pub const CALLOUT_PADDING_ICON: Rems = dp(12.);

/// The space between the icon of a callout and its text.
pub const CALLOUT_GAP: Rems = dp(8.);

/// The width of the input of a tab name while the user renames the tab.
pub const TAB_NAME_FIELD_WIDTH: Rems = dp(160.);

/// The space below a heading 1 block.
pub const HEADING_1_BOTTOM: Rems = dp(4.);

/// The space below a heading 2, 3, or 4 block.
pub const HEADING_BOTTOM: Rems = dp(1.);

/// The height of the bar above a table in a note. It holds the block handle of the table.
pub const TABLE_BAR_HEIGHT: Rems = dp(16.);

/// The padding around the text of a cell of a table in a note.
pub const CELL_PADDING: Rems = dp(8.);

// The sizes of single components and windows.

/// The least room that a part of the path of a page gets, with the `/` after it: about six
/// letters. With less room, `…` takes the place of the middle parts.
pub const CRUMB_MIN_WIDTH: Rems = dp(64.);

/// The widest that a page above the open page gets in the path.
pub const CRUMB_MAX_WIDTH: Rems = dp(160.);

/// The room for a `/` of a path, with the space at its two sides.
pub const CRUMB_SEPARATOR_WIDTH: Rems = dp(14.);

/// The room for the `…` button of a path, with the `/` after it.
pub const CRUMB_MORE_WIDTH: Rems = dp(40.);

/// The least room that the bar of a note keeps for the path. With less room, the bar leaves out the
/// time of the last change, and then "Private". It is the room of three parts.
pub const BREADCRUMB_MIN_WIDTH: Rems = dp(64. * 3.);

/// The room for the back and forward arrows in the bar of a note, with the space between them and
/// after them. A small button with an icon is 24 px wide.
pub const PAGE_BAR_ARROWS_WIDTH: Rems = dp(24. + 4. + 24. + 8.);

/// The room for the lock and "Private" in the bar of a note, with the space before them.
pub const PAGE_BAR_PRIVATE_WIDTH: Rems = dp(80.);

/// The room for the time of the last change in the bar of a note, with the space before it. The
/// longest text is a full date, such as "Last edited Nov 28, 2025".
pub const PAGE_BAR_EDITED_WIDTH: Rems = dp(180.);

/// The width of the name field in Settings → Profile.
pub const PROFILE_FIELD_WIDTH: Rems = dp(280.);

/// The height of the search field at the top of the search window.
pub const SEARCH_FIELD_HEIGHT: Rems = dp(52.);

/// The height of a row with two lines of text in a panel, such as a page in the Trash.
pub const PANEL_ROW_HEIGHT: Rems = dp(48.);

/// The widest that the list of the versions in the history of a page gets.
pub const HISTORY_LIST_WIDTH: Rems = dp(260.);

/// The most of the width of the history of a page that the list of the versions takes.
pub const HISTORY_LIST_SHARE: f32 = 0.47;

/// The part of the width of the search window that the preview of a page takes.
pub const SEARCH_PREVIEW_SHARE: f32 = 0.45;

/// The most of the width of a row of the search window that a title takes, when the row also shows
/// the line that matches.
pub const SEARCH_TITLE_SHARE: f32 = 0.45;

/// The width of each time column of the Library table.
pub const TABLE_DATE_WIDTH: Rems = dp(140.);

/// The narrowest that the Title column of the Library table gets before a time column folds.
pub const TABLE_TITLE_MIN_WIDTH: Rems = dp(160.);

/// The width of a column of a table view before the user drags its edge.
pub const COLUMN_WIDTH: Rems = dp(200.);

/// The narrowest that a drag makes a column of a table view.
pub const COLUMN_MIN_WIDTH: Rems = dp(100.);

/// The width of the name of a field under the title of a row.
pub const FIELD_NAME_WIDTH: Rems = dp(160.);

/// The width of a column of a board.
pub const BOARD_COLUMN_WIDTH: Rems = dp(260.);

/// The space between two columns of a board.
pub const BOARD_COLUMN_GAP: Rems = dp(16.);

/// The padding of a card of a board.
pub const CARD_PADDING: Rems = dp(10.);

/// The space between the top bar and the title of a database. It is less than on a page, thus more
/// rows show.
pub const DATABASE_TITLE_TOP: Rems = dp(48.);

/// The least height of the rows of a database. In a lower window, all of the view scrolls.
pub const DATABASE_ROWS_MIN_HEIGHT: Rems = dp(200.);

/// The least width of the names of the views. With less room, the buttons go under the names.
pub const VIEW_NAMES_MIN_WIDTH: Rems = dp(160.);

/// The height of a part of a setting of a view. The box around it is as high as a control.
pub const SETTING_PART_HEIGHT: Rems = dp(26.);

/// The narrowest that the value of a filter gets, thus its input has room for some text.
pub const FILTER_VALUE_MIN_WIDTH: Rems = dp(120.);

/// The width of the list of the choices or the pages under a value of a database.
pub const VALUE_PANEL_WIDTH: Rems = dp(280.);

/// The most rows of that list. A longer list scrolls.
pub const OPTION_LIST_ROWS: usize = 8;

/// The height that the list or the calendar under a value needs: eight rows of the list with its
/// frame, or a month of six weeks.
pub const VALUE_PANEL_HEIGHT: Rems = dp(290.);

/// The width of the calendar under a day: seven days of 32 px in 12 px padding.
pub const CALENDAR_WIDTH: Rems = dp(248.);

/// The height of a chip of a choice in a cell.
pub const CHIP_HEIGHT: Rems = dp(20.);

/// The height of the fade at the top or the bottom of a list that scrolls.
pub const FADE_HEIGHT: Rems = dp(32.);

/// The width of the icon picker: one line of ten cells of `ROW_HEIGHT`.
pub const PICKER_WIDTH: Rems = dp(30. * 10.);

/// The most that the groups of the icon picker take in height: 12 lines of icons with their group
/// names. A longer tab scrolls.
pub const PICKER_HEIGHT: Rems = dp(360.);

/// The height of a popover with the whole icon picker: the groups, the tabs, and the padding.
pub const PICKER_POPOVER_HEIGHT: Rems = dp(460.);

/// The height that most menus need. A menu opens below its trigger when the space below is at
/// least this, or at least the space above.
pub const MENU_HEIGHT: Rems = dp(320.);

/// The width of the slash menu, which lists the kinds of block.
pub const SLASH_MENU_WIDTH: Rems = dp(320.);

/// The most height of the slash menu. A longer menu scrolls.
pub const SLASH_MENU_HEIGHT: Rems = dp(400.);

/// The size of the box with the sign of a kind in the slash menu, such as "H1".
pub const SLASH_ICON: Rems = dp(20.);

/// The height of the format toolbar: 28 px buttons in 2 px padding, with its border.
pub const FORMAT_TOOLBAR_HEIGHT: Rems = dp(32.);

/// The height of the format toolbar with its colour menu: the toolbar, a 4 px gap, and the
/// menu, which has two rows of 28 px buttons 2 px apart in 4 px padding, with its border.
pub const FORMAT_TOOLBAR_COLOURS_HEIGHT: Rems = dp(104.);

/// The width of the link field under the selected text.
pub const LINK_FIELD_WIDTH: Rems = dp(320.);

/// The height of the link field: a 28 px input in 2 px padding, with its border.
pub const LINK_FIELD_HEIGHT: Rems = dp(32.);

/// The width of the find bar at the top right of a page.
pub const FIND_BAR_WIDTH: Rems = dp(320.);

/// The room at the top of a page that the find bar takes: 8 px above a bar of 34 px. A match
/// scrolls to a place below it.
pub const FIND_BAR_ROOM: Rems = dp(8. + 34.);

/// The most rows that the backlinks of a page show. A longer list scrolls.
pub const BACKLINKS_ROWS: usize = 8;

/// The width of the picture in a theme card, inside its border.
pub const THEME_PICTURE_WIDTH: Rems = dp(156.);

/// The width of the border of a theme picture.
pub const THEME_PICTURE_BORDER: Rems = dp(2.);

/// The height of a theme picture, with its border.
pub const THEME_PICTURE_HEIGHT: Rems = dp(104.);

/// The width of the sidebar in a theme picture.
pub const THEME_PICTURE_SIDEBAR: Rems = dp(44.);

/// The height of a line of text in a theme picture.
pub const THEME_PICTURE_TEXT: Rems = dp(3.);

/// The height of the title in a theme picture.
pub const THEME_PICTURE_TITLE: Rems = dp(6.);

/// The width of the list of tabs on the left of the settings.
pub const SETTINGS_TAB_LIST_WIDTH: Rems = dp(220.);

/// The most of the width of the settings that the list of the tabs takes.
pub const SETTINGS_TAB_LIST_SHARE: f32 = 0.36;

/// The narrowest that the side peek, and the note next to it, get.
pub const SIDE_PEEK_MIN_WIDTH: Rems = dp(400.);

/// The size of a new window.
pub const WINDOW_SIZE: Size<Pixels> = size(px(1280.), px(800.));

/// The smallest size of a window. As in Notion, below it the sidebar and the page do not both
/// fit.
pub const WINDOW_MIN_SIZE: Size<Pixels> = size(px(720.), px(480.));

/// The place of the window buttons of macOS, from the top left corner of the window. With it,
/// the 14 px high buttons are in the middle of the tab bar, and line up with the tabs.
pub const TRAFFIC_LIGHTS: Point<Pixels> = point(px(14.), px(11.));
