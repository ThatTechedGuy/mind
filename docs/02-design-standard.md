# Mind — Design Standard

The visual rules of Mind. Values come from the Notion macOS app 7.46.1, so that Mind looks and feels like Notion. Where the app gave no value, the value follows the rules of this document.

## 1. Colour

### 1.1 Surfaces
| Token | Light | Dark | Use |
|---|---|---|---|
| `bg-base` | `#FFFFFF` | `#191919` | Page body. |
| `bg-chrome` | `#FBFBFA` | `#202020` | Sidebar. |
| `bg-elevated` | `#FFFFFF` | `#252525` | Menus, popovers, modals. |
| `bg-hover` | `rgba(33,27,23,0.05)` | `rgba(255,255,255,0.055)` | Hover on rows, buttons, menu items. |
| `bg-pressed` | `bg-hover` + 0.045 alpha | `bg-hover` + 0.045 alpha | Pressed controls. |
| Sidebar selected | `rgba(0,0,0,0.03)` | `rgba(255,255,255,0.05)` | Current page in the sidebar. |
| Text selection | `rgba(35,131,226,0.28)` | `rgba(35,131,226,0.4)` | Selected text and blocks. |
| Modal backdrop | `rgba(15,15,15,0.6)` | `rgba(15,15,15,0.8)` | Area behind a modal. |

Rules:
- Hover and pressed fills are translucent, so they work on all surfaces.
- All greys are warm: they have a small brown tint.
- In dark mode, the sidebar is a little lighter than the page, so that its edge shows. Elevated surfaces are lighter than the page.

### 1.2 Text
| Token | Light | Dark | Contrast on page (light / dark) | Use |
|---|---|---|---|---|
| `content-primary` | `#2C2C2B` | `#F0EFED` | 14.0:1 / 15.3:1 | Body text, titles. |
| `content-secondary` | `#7D7A75` | `#ADA9A3` | 4.3:1 / 7.5:1 | Labels, sidebar text, icons. |
| `content-tertiary` | `rgba(55,53,47,0.4)` | `#7D7A75` | ≈2.2:1 / 4.1:1 | Placeholders, disabled text. |
| Divider | `rgba(55,53,47,0.09)` | `rgba(255,255,255,0.094)` | | Lines between items, table lines. |
| `border-primary` | `#E6E5E3` | `#383836` | | Input and card borders. |

### 1.3 Accent
| Token | Value | Use |
|---|---|---|
| Blue | `#2383E2` | Primary buttons, links, checkboxes. |
| Blue hover | `#0077D4` | Primary button on hover. |
| Blue pressed | `#006BC7` | Primary button when pressed. |
| `blue-80` | ≈ `#2783DE` | Focus ring. |

Blue is the only accent colour in the app frame. All other colours are content colours.

### 1.4 Content colours
These colours apply to text, highlights, and tags. Highlights use the translucent value, so they work on all surfaces. Select and tag fills use the solid value.

| Option | Text (both modes) | Light, solid | Light, translucent | Dark, solid | Dark, translucent |
|---|---|---|---|---|---|
| default | inherit | none | none | none | none |
| gray | `#7D7A75` | `#F0EFED` | `rgba(42,28,0,.07)` | `#383836` | `rgba(255,255,235,.1)` |
| brown | `#9F765A` | `#F5EDE9` | `rgba(139,46,0,.086)` | `#45362D` | `rgba(255,177,129,.191)` |
| orange | `#D27B2D` | `#FBEBDE` | `rgba(224,101,1,.129)` | `#53361F` | `rgba(255,147,75,.278)` |
| yellow | `#CB9434` | `#F9F3DC` | `rgba(211,168,0,.137)` | `#504425` | `rgba(255,205,75,.239)` |
| green | `#50946E` | `#E8F1EC` | `rgba(0,100,45,.09)` | `#263D30` | `rgba(108,255,172,.156)` |
| blue | `#387DC9` | `#E5F2FC` | `rgba(0,124,215,.094)` | `#233850` | `rgba(67,155,255,.239)` |
| purple | `#9A6BB4` | `#F3EBF9` | `rgba(102,0,178,.078)` | `#3C2D47` | `rgba(200,125,255,.2)` |
| pink | `#C14C8A` | `#FAE9F1` | `rgba(197,0,93,.086)` | `#4E2B3C` | `rgba(255,103,177,.23)` |
| red | `#CF5148` | `#FCE9E7` | `rgba(223,22,0,.094)` | `#502C29` | `rgba(255,104,92,.239)` |

## 2. Typography

### 2.1 Font families
| Token | Stack | Use |
|---|---|---|
| `font-sans` | `system-ui, -apple-system, "Segoe UI", Helvetica, "Apple Color Emoji", Arial, sans-serif` | UI and page text. |
| `font-mono` | `Menlo, Courier, monospace` | Code. |

### 2.2 Weights
| Regular | Medium | Semibold | Bold |
|---|---|---|---|
| 450 | 550 | 650 | 750 |

### 2.3 Scale
| Token | Size / line height | Weight | Ratio to body |
|---|---|---|---|
| Page title | 40 / 48 px | 750 | 2.5× |
| Heading 1 | 30 / 39 px | 650 | 1.875× |
| Heading 2 | 24 / 31.2 px | 650 | 1.5× |
| Heading 3 | 20 / 26 px | 650 | 1.25× |
| Heading 4 | 18 / 23.4 px | 650 | 1.125× |
| Page body | 16 / 24 px | 450 | 1× |
| UI body | 14 / 20 px | 450 | |
| UI small | 12 / 16 px | 450 | |

Rules:
- Line height is 1.5 for body text and 1.3 for headings.
- Sidebar rows use 14 px regular. Sidebar section labels use 12 px.
- iPhone text inputs use 16 px.
- Titles, headings, and body text have no letter spacing.
- Space above a heading block: Heading 1 32 px, Heading 2 22 px, Heading 3 and 4 16 px. Space below: Heading 1 4 px, others 1 px.

## 3. Spacing and layout

### 3.1 Spacing
The base unit is 1 px. The steps are 0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 30, 32, 36, 40, 44, 48, 52, 56, 64, 72, 80, and 96 px. Most values are multiples of 4.

### 3.2 Containers
| Item | Value |
|---|---|
| Page content width | 900 px maximum, padding included. In a narrow window, side padding is `max((width − 900) / 2, 20)`. |
| Page side padding | Mac 96 px. iPhone 24 px. |
| Sidebar width | 240 px default, 240–480 px range. iPhone: 87% of the screen width, 320 px maximum in landscape. |
| Topbar height | 44 px. |
| Nested block indent | 1.5em (24 px at body size). |
| Modal | Compact layout in a window narrower than 900 px. |
| Space above the page header | 102 px. |
| Title top padding | 20 px. |

### 3.3 Components
| Component | Value |
|---|---|
| Sidebar row | 30 px high, 8 px side padding, 6 px radius, 14 px regular text. |
| Page tree | The rows of the sidebar under "Private". Each level has an indent of 8 px, for 8 levels at most. While the pointer is on a row, the chevron of the toggle takes the place of the icon of a page with pages inside, and the `…` and `+` buttons show at the right end, 2 px apart. A drag of a row makes the row pale (0.4) and shows the drop. In the top or bottom quarter of a row, a 3 px `accent` line shows between the rows, from the indent of the new place to the end of the row. In the middle of a row, the row has the fill of selected text, and the page goes inside it. Near the top or bottom edge, 48 px, the list scrolls. |
| Favourites | The rows of the sidebar under "Favourites", above "Private". They have the look of the page tree, and the two sections scroll as one list with their headers. A page opens and closes in each section on its own. A drag of a favourite shows the 3 px `accent` line between two favourites, and a drop changes only their order. A row does not drop in the other section, and a page inside a favourite does not move there. |
| Back and forward | Two small ghost buttons with the icons `arrow-left` and `arrow-right`, 4 px apart, at the left end of the bar above the page. They show on each tab, also on the Library and on an empty tab. An arrow with no place to go to is disabled. The path starts 8 px after them. They go away only when the bar has no room for them and the `…` button. They have no keyboard shortcut. |
| Breadcrumb | The path of a page, in the bar above the page and in the bar of the side peek: the titles, with no icon, and a `/` in `content-tertiary` between them. The open page is in `content-primary`. The pages above it are in `content-secondary`, at most 160 px wide, 4 px side padding, 6 px radius, with the hover fill. At most four parts show. In a longer path, a `…` button takes the place of the middle parts, and its menu shows them. With less than 64 px for each part, `…` hides more parts. In a narrow bar, the time of the last change goes away first, and then "Private". |
| Menu | 200 px minimum width. Items: 8 px side padding, 4 px vertical padding (12 px on the iPhone), 6 px radius. |
| Text input | 28 px high, 3 × 6 px padding. |
| Button | Small 28 px, medium 32 px, large 36 px high. Side padding 8, 12, and 14 px. 6 px radius. |
| Block | 3 px vertical padding, 2 px side padding, 2 px gap between blocks. |
| Block handle | Drag handle 18 × 24 px, add button 24 × 24 px, 14 px icons, 4 px radius. They sit left of the block, in the side padding. |
| Slash menu | 320 px wide, 400 px maximum height, then scroll. Items 28 px high with a 20 px icon. Section labels: UI small, `content-secondary`. |
| Link menu | The menu that `[[` opens. It has the frame, the items, and the keys of the slash menu. Each item has the icon and the title of a page, with the letters that match in bold. The last item is "New page", with a `+` sign, for a title that no page has. |
| Find bar | 320 px wide, 2 px padding, 28 px controls. It floats 8 px below the top edge and 16 px from the right edge of the page. It has the field, the count in UI small `content-secondary` ("2 of 5", or "No results"), and three icon buttons: previous, next, and close. With no match, the arrows are in `content-tertiary`. All the matches in the page have a yellow fill, and the current match has the fill of selected text. |
| Backlinks | One 28 px row under the title, only when a page links to this page: the chevron of a toggle and "3 backlinks", UI text in `content-secondary`. It is closed at first. Open, it shows a 30 px row for each page with its icon and title, at most 8 rows, then it scrolls. In the side peek, a backlink or a link to a page opens the page in the side peek. |
| Link to a page | The look of a link. When its page is in the Trash or was deleted, it is in `content-tertiary` with a line through it. |
| Search row | 30 px high. The icon, then the title. For a match in the text, the title takes at most 45% of the row, and the line that matches follows it in UI small `content-tertiary`, with its words in bold. The line starts near the match. |
| Format toolbar | 32 px high, 28 px buttons, 2 px padding. It sits 8 px above the selection. |
| Toggle | Chevron 12 px in `content-secondary`, in the centre of the 24 px marker box. 16 px hover fill with a 4 px radius. It points right while the toggle is closed, and turns down in 200 ms, with no overshoot, when it opens. The text has the look of body text. |
| Toggle heading | The text has the look of its heading, 1 to 4. The chevron has the look of the toggle chevron, in the centre of the first line of the heading. |
| Callout | 16 px padding (12 px on the icon side), 24 px icon box with a 20 px 💡, 8 px gap, 6 px radius, 4 px above and below. The fill is the highlight fill of its colour. Default fill: gray, translucent. Colour in the menu of the block handle shows the nine fills. Its children show below the box. |
| Tabs block | One row of tab names over a 1 px `divider` line. Each name is UI body text in `content-secondary`, with 8 px side padding and 4 px top and bottom padding. The active name is in `content-primary` with a 2 px line under it. A 20 px `+` button follows the last name. A double-click on a name opens a 160 px field in its place. The row scrolls sideways when the names do not fit. |
| Picture | The picture at the width of its file, or the width that the user dragged, at most the text column, with the shape of the file and the 6 px radius. 4 px above and below. While the file loads, a `bg-hover` box of the same size. A drag of the right edge sets the width, at least 48 px. An empty picture block shows "Add an image" in `content-secondary` on `bg-hover`, with 12 px side padding, 8 px top and bottom padding, and the 6 px radius. |
| HTML artifact | Its code has the look of an HTML code block, with the switch "Code" and "Page" in the place of the language button. The buttons have the look of the language button: UI small text in `font-sans`, also over the code. The button of the mode that shows is in `content-primary` on `bg-hover`, 2 px apart. The switch "Load from the internet" is at the right end of the bar: the small switch of the settings, in `accent`, with its label in small `content-secondary` text. It is off in a new artifact. Its page shows under the switch, 4 px below it, as wide as the text column, 400 px high at the start, with the 1 px `border-primary` border and the 6 px radius. A drag of the bottom edge sets the height, at least 80 px. 4 px above and below. The button of the full view is at the right end of the bar, 8 px after the switch: a 28 px icon button with two arrows out (`maximize-2`), clear until the pointer is on the row. In a narrow row, the switch cuts its label, and the button stays. The full view fills the window below the tabs, also over the sidebar, on `bg-base` with 8 px padding. The page fills the height under the bar and has no resize edge. In the full view, the button shows two arrows in (`minimize-2`), and it and Esc close the full view. |
| Code block | 16 px padding, 36 px top padding for the language button, which has UI small text in `font-sans`. 14 px `font-mono`, line height 1.5, 6 px radius. Fill: gray, translucent. |
| Table block | A 16 px bar above the cells holds the block handle of the table. Cells 8 × 8 px padding, 120 px wide at the start, 48 px minimum width after a drag of the column edge, 1 px `divider` lines. The rows meet, with no gap. Header row and header column fill: the gray fill of a callout. On the table under the pointer: a row handle (18 × 24 px) left of the row, a column handle (24 × 18 px) on the top line of the column, and 16 px `+` bars in the hover fill, 4 px below the last row and 4 px right of the last column. Their space is always there, thus the rows do not move. |
| Table view | Rows and header 32 px high, with 1 px `divider` lines. Header text: UI body, `content-secondary`, with the icon of the type of the field. Columns 200 px by default, 100 px minimum. A click on the name of a column opens the menu of its field, and a drag of its edge sets its width. A 32 px `+` button follows the last name. Selected cells have the fill of selected text, and the cell with the keys has a 2 px `focus-ring` line. |
| Board view | Columns 260 px wide, 16 px apart, 32 px header. Cards: 10 px padding, 8 px apart, 10 px radius, `bg-elevated`, `shadow-sm` with outline. A card shows its title, on two lines at most, and one line for each value. The column under a drag has the hover fill. |
| Views of a database | The names of the views have the look of a tabs block. At the right end of the row: four 28 px icon buttons, for the filter, the sort, the group, and the fields. The settings of the view are in a line under the names: 28 px boxes with a 1 px `border-primary` line and the 6 px radius, 8 px apart. With less than 160 px for the names, the buttons go on a line under them. The rows are at least 200 px high: in a lower window, all of the view scrolls. A database that loads for more than 0.3 s shows “Loading…” in `content-tertiary` in the middle of its tab. After an error, the text is “This database did not load”, with the button “Try again” under it. |
| Value of a database | The value opens in its own place. In a list, the value stays in front of the typed text and takes 60% of the width at most. The choices, the pages, or the calendar show in a panel under it: 280 px wide, eight 30 px rows, then scroll. A choice is a 20 px chip in its highlight fill, with 4 px side padding and the 4 px radius. |
| Fields of a row | Under the title of the page, one 32 px line for each field: the icon and the name in `content-secondary`, 160 px wide, and then the value. An empty value shows "Empty" in `content-tertiary`. |
| Panel | A modal for one task: the settings, the page history, the Trash, or the keyboard shortcuts. One shows at a time. It has the title in UI text, medium weight, and a close button in its top corners. Esc and a click outside it close it, and the keys go back to the page. |
| Panel row | 48 px high, 8 px side padding, 6 px radius. The first line is UI text, and the second line is UI small text in `content-secondary`. |
| Page history | The preview of the version is at the left, on `bg-elevated`, only to read. The list of versions is at the right on `bg-chrome`, 260 px wide, and at most 47% of the panel. A row has the time and the author. The first row is "Now". ↑ and ↓ select. The button "Restore" is under the list, in `accent`, disabled for "Now". |
| Trash | It opens from the row "Trash" of the sidebar, above "Settings". A search field, then a panel row for each page: its icon, its title, the days that are left, and the number of pages inside it. At the right end, two icon buttons: Restore, and "Delete for ever" in red, which asks first. The line at the bottom tells the 30 days. |
| Change bar | An `accent` line, 2 px wide, 4 px left of a block that an assistant changed, as high as the row of the block. The text does not move. It goes away after the user looked at the block for some seconds. |
| Assistants | A tab of the settings: the three modes with a hint, a switch with the pages in which assistants can write, and one command for each assistant in `font-mono` with a copy button. |
| Sync | A tab of the settings. Off, it asks "This is my first Mac" or "Another Mac syncs already". The first has a row of small buttons for the kind of storage: "Amazon S3", "Cloudflare R2", and "Other". The picked one has the fill of a picked row, and the row wraps when the panel is narrow. Then only the fields of that kind, two in a row: Amazon S3 has the region and the bucket, Cloudflare R2 has one field for the S3 API address of the bucket, and Other has the address, the region, and the bucket. All of them have the two keys, and "Turn on sync" in `accent`. The second shows one field for the setup code and "Join". A failure shows under the button in red, and changes no notes. On, it shows the state with its icon and reason, and "Try again" when sync stopped or is offline. Then the storage, "Show code", which asks for Touch ID or the password first, and "Turn off" in red, which asks first. The code shows in `font-mono` with a copy button, and a line that asks the user to keep it in a password manager. |
| Sync icon | A 20 px icon button at the right end of the row "Settings", only while sync is on: a cloud with a check (synced), with arrows (syncing), with a line through it (offline), or with `!` in red (stopped). Its tooltip has the state and the reason. When changes met, a 6 px purple dot (the purple text colour) is at its top right, and the tooltip tells their number. A click opens the Sync tab. |
| Changes that met | In the Sync tab, under the state while sync is on, and at the end while it is off, only when the list has items. A line "3 changes met" with a small `content-secondary` hint that each device that syncs lists them, and "Remove all" (outline, small) at the right, which asks first. Each Mac that syncs shows the same items, and a removal on one Mac removes the item on all of them. Then a panel row for each change, the newest first: what happened and on which page, and under it the other version or where it is. At the right end, two small ghost icon buttons: `clock` for the other version in the page history, only when the history has it, which is only on the Mac that joined the changes, because old versions do not sync, and `x` to remove the item. A click on the row opens the page at its line, or the Trash for a page in the Trash. A row whose page is gone has no click. Eight rows show, then the list scrolls. |
| Mark of the same words | The change bar in the purple text colour, which no theme has as its accent, on a line that has both versions of the same words after a merge of sync, on each Mac that syncs. It goes when the user changes the words of the line or restores the other version, not after a look. It wins over the mark of an assistant on the same block. |
| Question of an assistant | A native alert: "Let Claude Code change your notes?", what it wants to do, and the buttons "Allow" and "Don’t allow". The Dock icon asks for attention. |
| Keyboard shortcuts | The commands in groups, in UI text, with their keys at the right end in small `content-secondary` text on `bg-hover`. |

### 3.4 Radius
The steps are 0, 2, 4, 6, 8, 10, 12, 14, 16, 20, and 24 px, plus full (9999 px). Rows, menu items, buttons, and blocks use 6 px. Menus, popovers, and cards use 10 px.

## 4. Depth

Mind is flat. It has no grain and no page gradient.

| Effect | Value | Use |
|---|---|---|
| `shadow-sm` | `0 4px 12px #42230308, 0 1px 2px #42230308` | Small floating items. |
| `shadow-md` | `0 8px 12px #42230308, 0 2px 6px #42230308` | Menus, popovers. |
| `shadow-lg` | `0 20px 24px #2a1c0012, 0 5px 8px #42230308` | Large floating panels. |
| `shadow-xl` | `0 24px 72px -24px #1b150030, 0 8px 32px #2a1c0012` | Modals. |
| Outline shadow | Each shadow plus a 1 px translucent ring, inset in dark mode. | Edges of floating layers. |
| Backdrop blur | `blur(48px)` | One overlay only. |
| Fade mask | `blur(6px)`, gradient from transparent to black at 40% | End of a clipped preview. |
| Disabled opacity | 0.4 | Disabled controls. |
| z-index | Overlay 200, modal backdrop 999, system overlay 10000. | Stacking. |

Rules:
- Shadows are warm brown, with 3% to 19% alpha.
- Colour, not a shadow, separates the page from the sidebar.
- The content gives the colour. The app frame stays grey.

## 5. Motion

### 5.1 Tokens
| Token | Value |
|---|---|
| `ease-default` | `cubic-bezier(.45, 0, .55, 1)` |
| `ease-enter` | `cubic-bezier(.33, 1, .68, 1)` |
| `ease-exit` | `cubic-bezier(.55, 0, .45, 1)` |
| `duration-default` | 200 ms |

### 5.2 Transitions
| Transition | Use |
|---|---|
| `background 100ms ease-out` | Hover fills. The most frequent transition. |
| `background 150ms ease` | Sidebar row hover. |
| `opacity 100ms ease-out` | Small controls that show and hide. |
| `transform 200ms ease-out` | Small moves. |
| 200 ms `ease` | Sidebar slide, block-handle fade-in. |
| `transform 0.25s cubic-bezier(.34,1.56,.64,1)` | Spring with overshoot, on a few components only. |
| 35 ms stagger | Breadcrumb items that expand from the centre. |

Motion is short and plain: 100–150 ms for hover fills, 200 ms for panels.

### 5.3 Reduced motion
When the OS "reduce motion" setting is on:
- All transitions and animations take 0.01 ms and play one time only.
- Scroll jumps are instant.

## 6. Accessibility

| Area | Rule |
|---|---|
| Focus | A 2 px solid `blue-80` outline, on keyboard focus only. |
| Primary text | 14.0:1 light, 15.3:1 dark. Passes WCAG AA and AAA. |
| Secondary text | 4.3:1 light. Near the AA limit of 4.5:1. |
| Tertiary text | ≈2.2:1 light. Below AA, so use it only for placeholders and disabled text. |
| Accent | Blue on white is 3.9:1. Passes the 3:1 limit for controls. Fails the 4.5:1 limit for small text. |
| Content colours | On white, all text colours except pink are below 4.5:1. Yellow is the lowest, at 2.7:1. |
| Text size | UI text 12 px minimum. Page body text 16 px. |
| Motion | Full reduced-motion support (5.3). |
