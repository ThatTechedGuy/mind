# Mind — Site Contract

This contract describes the screens of Mind v1 on the Mac. The iPhone app has a native layout with the same content and the same UI text. Visual values are in `03-design-standard.md`.

Mind copies the structure, the UI text, and the behaviour of the Notion macOS app 7.46.1. Mind v1 has only the parts that this contract gives. Do not add a part of Notion that is not in this contract.

Labels: **[I]** = inferred, not measured. **Open** = this contract gives no rule. See section 4.

## 1. Page Structure

| # | Section | Purpose |
|---|---|---|
| 1 | Sidebar | Gives access to search and the page tree. |
| 2 | Topbar | Shows the page location and the page actions. |
| 3 | Page header | Identifies the page with a title and properties. |
| 4 | Page body | Holds the blocks of the page. |
| 5 | Backlinks | Shows the pages that link to this page. |

Surfaces that open on demand:

| # | Surface | Purpose |
|---|---|---|
| 6 | Quick find | Finds and opens a page from the keyboard. |
| 7 | Slash menu | Inserts a block at the caret. |
| 8 | Block menu (`⋮⋮`) | Changes, moves, or deletes a block. Sets the text colour or the highlight colour of all its text. |
| 9 | Settings | Changes the app settings. |
| 10 | Find in page | Finds text in the current page. Mac only. |
| 11 | Shortcut help | Lists the keyboard shortcuts. Mac only. |

## 2. Content Inventory

### 2.1 Sidebar
The accessibility label of the sidebar is "Sidebar". The fields are in this order from top to bottom.

| Field | Content | Constraints |
|---|---|---|
| Search | "Search". | Fixed label. It opens quick find. |
| Favorites | Pages that you starred. | The section shows only when it has pages. [I] |
| Private | Your page tree. | Section header "Private". |
| Bottom group | "Settings". | Fixed label. |
| Page row | Icon, title, and two hover actions. | One line with an ellipsis. A list shows 5, 10, 15, 20, 50, or all items. |

### 2.2 Topbar
| Field | Content | Constraints |
|---|---|---|
| History buttons | "Go back", "Go forward". | Mac only. |
| Breadcrumb | The ancestors, then the current page. | It shows a maximum of 2 ancestors. An ancestor is a maximum of 160 px wide. The current page is a maximum of 240 px wide. Text that does not fit ends in an ellipsis. Hidden ancestors go into a "…" button with the tooltip "{count} more". |
| Favorite | "Favorite" or "Favorited". | Toggle. |

### 2.3 Page header
| Field | Content | Constraints |
|---|---|---|
| Title | The page name. | Placeholder "Untitled". |
| Properties | Database properties and "Add a property". | Only on database pages. |

### 2.4 Page body
**Block types in the slash menu**

| Group | Types |
|---|---|
| Basic | Text, To-do list, Heading 1–4, Table, Bulleted list, Numbered list, Toggle list, Toggle heading 1–4, Quote, Divider, Callout |
| Database | Full-page database |
| Media | Image, Code |

"Full-page database" makes a child page that is a database. A database page has the table view and the board view.

**Placeholders**

| Block | Text |
|---|---|
| Empty text block with focus | "Press / to insert blocks" |
| Slash menu open | "Type to filter…" |
| Headings | "Heading 1" to "Heading 4" |
| To-do, list, toggle | "To-do", "List", "Toggle" |
| Empty toggle | "Empty toggle. Click or drop blocks inside." |
| Callout | "Type something…" |
| Quote | "Empty quote" |
| Image caption | "Write a caption…" |

Long text that Mind shortens ends with a "more" link.

### 2.5 Backlinks
| Field | Content | Constraints |
|---|---|---|
| Backlinks panel | The pages that link to this page. | The label is "{n} backlinks" or "No backlinks". |

### 2.6 Tone of UI text
UI text uses sentence case, for example "Add a property" and "Go back". Tooltips tell what the action does, for example "Add a page inside".

## 3. Behaviour Spec

### 3.1 Navigation
| Action | Result |
|---|---|
| Click a link or a sidebar row | The page opens in the window. |
| Right-click a link | The menu shows "Open in new window". |
| Click the breadcrumb "…" | The items expand in the bar if the main area is 700 px or wider and 4 or fewer items are hidden. If not, a popup opens. |
| Window size | Minimum 640 × 480 px. The title bar is hidden. The window buttons are at (13, 13). |

**Keyboard**

| Keys | Action |
|---|---|
| `⌘P` | Open quick find. |
| `⌘K` | Add a link to the selected text. With no selection, open quick find. |
| `⌘[` / `⌘]` | Go back / go forward. |
| `⌘⇧U` | Go to the parent page. |
| `⌘\` | Show or hide the sidebar. |
| `⌘N` | New page. |
| `⌘F` | Find in page. |
| `⌘/` | Open the block menu for the selected blocks. |
| `⌘D` / `⌘⇧↑` `⌘⇧↓` | Duplicate the block / move the block. |
| `⌘⌥0`–`9` | Change the block type. |
| `⌘⌥T` | Open or close all toggles. |
| `⌘⇧P` / `⌘⇧R` | Move the page / rename the page. |
| `⌘E` / `⌘⇧H` / `⌘⇧S` | Inline code / highlight / strikethrough. |
| `⌘⇧L` | Change between light mode and dark mode. |
| `⌘,` / `⌘⌥/` | Settings / shortcut help. |

### 3.2 Scroll
- The topbar does not scroll with the page. [I]
- The breadcrumb always shows the current page. The topbar does not change when the title scrolls away. [I]
- During a drag or a selection, the page scrolls when the pointer is near an edge. The edge zone is 10% of the scroll area height (20% on the iPhone), with a minimum of 20 px. The horizontal zone is 8%.
- A block that you jump to stops 72 px below the top of the scroll area.
- With reduced motion on, jumps are instant, not smooth.

### 3.3 Hover states
| Element | On hover |
|---|---|
| Sidebar row | The background fills. A "…" button ("Delete, duplicate, and more…") and a "+" button ("Add a page inside") show. They also show on keyboard focus and on the iPhone. |
| Block | A "+" button and a `⋮⋮` handle fade in at the left of the block. The fade takes 200 ms. The block background does not change. |
| "+" button | Tooltip: "Click to add below. Option-click to add a block above". |
| `⋮⋮` handle | Tooltip: "Drag to move, click to open menu". |
| Button, menu item | The background fills in 100 ms. |
| Tooltip | It opens after 150 ms. Block-handle tooltips open after 300 ms. |
| Hidden sidebar | The sidebar floats in when the pointer goes to the left edge. See 3.4. |

### 3.4 Hidden sidebar and iPhone
The sidebar widths are in design standard 3.2.

| Condition | Change |
|---|---|
| Sidebar hidden on the Mac | The sidebar moves out to the left and fades out. When the pointer goes to the left edge, it floats back in. It floats 15 px below the topbar, with rounded corners and a shadow. It closes when the pointer leaves it. |
| iPhone | The page fills the width. Sidebar row buttons always show. |

### 3.5 Transitions and animations
The motion values are in design standard section 5.

## 4. Open items

This contract gives no rule for these items. Use the simplest behaviour and write it in your report.

| Item | Section |
|---|---|
| The left-to-right order of the topbar fields. | 2.2 |
| The maximum length of a page title. | 2.3 |
| A rule that restores the scroll position. | 3.2 |
| Hover states of table cells and board cards. | 3.3 |
| The motion of menus and toasts. | 3.5 |
| The layout of find in page and of shortcut help. | 1 |
| The parts that Notion does not have: sync status, the conflict banner, the marks on agent changes, and the permission prompt. | — |
