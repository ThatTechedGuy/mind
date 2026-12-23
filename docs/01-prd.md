# Mind — Product Requirements

Version 1.0 · 2026-12-06

## Vision

Mind is one notes app for one person. It replaces Notion and Obsidian.

- It looks and feels with heavy inspiration from Notion.
- It is very fast, and it works with no internet, on the Mac and the iPhone.
- AI coding assistants, such as Claude Code and Amp, can do anything on Mind (e.g - read, write, find, link notes, change settings etc)

Not in v1: a public website for your notes, plugins, Android, Windows, Linux, and use by more than one person.

## Users

- One user (me)
- AI Assistants (Claude & Amp Code)

## Features

### Must-have (v1)

All features work on the Mac and the iPhone, except the ones marked "Mac only". On the iPhone, you tap instead of hover, and there are no keyboard shortcuts.

**Your notes**
- You own your notes. They stay on your devices, in one database.
- Each page has a history, like Google Docs. You can see and restore any old version.

**Editor**
- A page is made of blocks: text, headings in 4 sizes, lists, to-dos, quotes, highlighted boxes, dividers, code, images, tabs, and sections that open and close.
- Add HTML artifacts to a page. They show live on the page, you can edit their code in Mind, and they can load content from the internet.
- Headings can also open and close.
- Type `/` to add a block from a menu.
- Type shortcuts, such as `#` for a heading or `-` for a list, to change a block as you type.
- Drag the handle next to a block to move it like we do in Notion. Click the handle for more options.
- Text styles: bold, italic, underline, strikethrough, code, link, text colour, and highlight colour.
- Undo and redo.
- Select many blocks, then move, indent, delete, or change them.
- Select text to show a toolbar of text styles.
- Simple tables that you edit like a spreadsheet: press Tab to go to the next cell, and sort a column.
- Code shows in colour.

**Links**
- Type `[[` to link to a page. Mind suggests page names as you type.
- Each page shows the pages that link to it.
- When you rename a page, all links to it change too.

**Databases**

A database is a list of pages that have the same fields, like a spreadsheet where each row is a page.
- Field types: text, number, one choice, many choices, date, checkbox, web link, and link to a page in another database.
- Show a database as a table, or as a board of cards in columns.
- Filter, sort, and group each view.

**Finding your way**
- A sidebar shows all pages as a tree. Drag a page to move it or to put it inside another page.
- "Move to Trash" moves a page and the pages inside it to the Trash. The Trash keeps them for 30 days, and you can restore them.
- Quick find (`⌘P`) searches page titles and all text, and finds near matches.
- Pin your favourite pages to the sidebar.
- Back and forward.
- The page path at the top of the page.
- Find text in a page (`⌘F`). Mac only.
- A list of all keyboard shortcuts. Mac only.
- Open a page in a new window. Mac only.

**Look**
- Light, dark, or the same as the system.

**Sync**
- Your notes sync between the Mac and the iPhone. Mind needs no account.
- To set up the iPhone, copy a setup code on the Mac and paste it on the iPhone.
- Only your devices can read your notes.
- When you change the same page on both devices, Mind combines the changes. If it cannot, it keeps both versions and tells you.
- An icon shows the sync state: synced, syncing, offline, or error.

**AI assistants** (Mac only)
- Assistants can search, read, list, create, add to, change, and move pages. They can also set page fields, filter databases, and find the pages that link to a page.
- When Mind is open, it shows each assistant change immediately, and you can undo it.
- Mind records which assistant made each change, and marks the changed blocks on the page.
- For each notes folder, choose what assistants can do: only read, ask you before each change, or change freely. You can also let them write only in some folders. In "ask you" mode, a change fails when Mind is closed.

### Should-have (first after v1)

**Your notes**
- Save a page as a PDF or a web page

**Editor**
- A table of contents block
- An icon and a cover image for each page
- Outline keys: move, fold, and zoom into a list item
- Paste from a web page and keep its layout
- Columns
- A block that shows the same content on many pages

**Links**
- Link to one block, or show that block on another page
- Tags, and a list of all tags
- Find pages that name a page but do not link to it
- Preview a linked page when you hover over the link
- Other names for a page, so that links can use any of them
- Link to dates, and type dates in words, such as "next Friday"

**Databases**
- Templates for new rows
- Show a filtered database on any page
- A database inside a page
- List view
- Calendar view

**Tasks**
- Due dates and priorities on to-dos
- One view of the to-dos from all pages
- Move unfinished to-dos to the next day
- A calendar in the sidebar

**Finding your way**
- A command menu, with your own keyboard shortcuts
- Page templates that fill in values, such as today's date
- Tabs
- Open a page in a side panel or a pop-up
- Recent pages
- A list of the headings on the page
- Search filters, such as "only in this folder"

**Capture**
- Save to Mind from the iPhone Share button
- A quick-note window that you can open from any app on the Mac

**Drawing**
- Show and edit drawings on a page, such as Excalidraw drawings and SVG images
- Show a page as a mind map

**Look**
- Choose the font, the page width, and the text size

**AI in Mind**
- A chat panel (`⌘;`) that searches, reads, and changes your notes
- Use your own AI account key, Amp, or Claude Code
- Answers show numbered links to their sources
- Chat history
- Type `@` to add a page to the chat
- See each step the AI took, and the changes it made
- Undo all changes from one AI answer
- The AI asks before risky actions
- Select text and ask the AI to change it
- One-click actions: improve, shorten, fix, summarise, translate
- Press Space on an empty line to ask the AI
- Choose the AI model
- Search by meaning, on your device

### Nice-to-have (later)

**Your notes**
- Import from Notion
- More than one notes folder
- Tidy the page format when you save

**Editor**
- Spell check
- Maths formulas
- Diagrams from text
- Button blocks
- View PDFs
- Web link previews
- Focus mode
- Word count

**Links**
- A map of the pages near a page
- A map of all pages and their links

**Databases**
- Gallery view
- Timeline view
- Formulas
- Totals from linked pages
- Charts
- Forms
- Sub-items, and items that wait for other items
- Automations

**Tasks**
- Repeating to-dos
- Weekly and monthly notes
- A day planner
- Reminders

**Finding your way**
- Split view
- A start page
- Saved window layouts
- Icons and colours for folders

**Capture**
- Save web pages from the browser
- Voice notes on the iPhone
- An iPhone home screen widget
- Import highlights from Readwise and Kindle

**Drawing**
- A whiteboard
- Flashcards that repeat at the right time

**Look**
- Your own theme colours

**Devices**
- Face ID lock on the iPhone
- Android
- Windows and Linux

**AI assistants**
- A log of all assistant changes
- Link a note to a code project

**AI in Mind**
- Ask, Plan, and Research modes
- Related notes
- Quick answers in quick find
- AI blocks that write content on a page
- The AI fills in page fields
- Your own AI helpers that start on events
- A page where the AI keeps what it learns about you
- Connect the AI to other tools
- Web search for the AI
- AI use and cost
- AI on the iPhone
- Make images with AI

**Cut:** scripts in templates, slides, Vim keys, publish to the web, a prompt library, meeting notes.

## Rules

- **Notion first.** Where Notion and Obsidian work differently, Mind works like Notion.
- **Your notes stay yours.** They are on your devices, not on a Mind server.
- **Offline first.** Each device has a full copy of your notes. All features except AI work with no internet. Sync runs in the background when there is a connection. HTML artifacts that load web content need the internet.
- **Private.** Mind sends no usage data. It goes online only for sync, AI, or an HTML artifact that loads web content.
- **Setup code.** Only the setup code can unlock your synced notes. Keep a copy in your password manager.
- **No data loss.** Mind saves each edit within 1 second. A crash never damages a note.
- **Safe assistants.** An assistant cannot delete notes or write outside the folders you allow. You can undo each assistant change.
- **Fast.** Scrolling and typing are always smooth, even on very long pages.

## Design

Mind looks like Notion: calm, flat, and focused on your content. Warm greys frame one reading column. Blue is the only accent colour. Other colours are only for your own text and blocks. Controls show only when you hover. Light and dark modes get equal care. `02-design-standard.md` gives the exact values.

## Success

| What must be true | How to check |
|---|---|
| Mind is your only notes app for 30 days in a row. | Keep a log. No note goes to another app. |
| You lose no edits in those 30 days. | Look in the page history for missing or reverted text. |
| Scrolling, typing, and dragging blocks are smooth on a page of 10,000 blocks. Text shows with no delay that you can see. | On a 120 Hz Mac screen, 95% of frames take less than 8.3 ms. Text shows less than 8 ms after a key press. |
| Mind opens in less than 0.8 s. Quick find answers in less than 50 ms with 50,000 pages. | Time both on a test folder of 50,000 generated pages. |
| A change on the Mac shows on the iPhone within 5 s after you open the app, with no manual refresh. | Change a page on the Mac, open the iPhone app, and time it. |
| Claude Code and Amp can each create, change, and filter pages. Each change shows in the open app, and you can undo it. | Give each assistant one task while Mind is open. Undo each change. |
| An assistant cannot write outside the allowed folders. | Set the allowed folders. Ask an assistant to write outside them. |
