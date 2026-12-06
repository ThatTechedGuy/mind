# Mind — Product Requirements Document

Version 1.0 · 2026-12-06

## 1. Vision

Mind is one app that replaces Notion and Obsidian for one person. Its editor and databases behave as Notion's do. It stores your pages as Markdown files that you own. It is fast: 120 fps, instant search, native on Mac and iPhone, and fully offline. Your coding agents can read and write the vault as safely as you can.

Not in v1: web publishing, a plugin marketplace, Android, Windows, Linux, and more than one user.

## 2. User Personas

### 2.1 You, the owner
| Situation | Need | Pain today |
|---|---|---|
| At the Mac, you plan a project and write. | A fast block editor, links, and databases. | Notion is slow and needs a network. Obsidian's editor and databases are weaker. |
| On the iPhone, you capture, read, and edit notes. | The same vault, current within seconds, with the same block editor as the Mac. | Obsidian mobile editing is weak. Notion offline is limited. |
| Each day, you keep a journal, to-dos, and a reading list. | One place for all of it, in files you keep for life. | The data is split across two apps, and export from Notion loses structure. |

### 2.2 The coding agent (Claude Code, Amp)
| Situation | Need | Pain today |
|---|---|---|
| It works in a code repository and needs the project notes. | Typed search, read, write, and database queries. | It searches raw files and cannot query databases. |
| It changes your notes. | Safe permissions. You see each edit in the app, and you can undo it. | Its edits are invisible until you open the file, and nothing limits where it writes. |

## 3. Feature List

IDs come from the feature picker. The screens are in `02-site-contract.md`. The visual values are in `03-design-standard.md`.

### 3.1 Must-Have (v1)
Each Must-Have feature works on the Mac and on the iPhone. The exceptions are Agents (A1, A3–A6), Git auto-commit (S9), and find in page, shortcut help, and new windows (N17–N19), which are on the Mac only. On the iPhone, touch controls replace hover controls and keyboard shortcuts.

| Area | ID | Feature |
|---|---|---|
| Vault | S1 | A vault is a folder. Each page is one `.md` file. Its child pages are in a folder with the same name. |
| | S2 | Page properties are in YAML front matter. |
| | S3 | The app keeps each block ID (`^id`) that is in a file. It adds no block IDs in v1. |
| | S4 | Attachments go in `_assets/`. The file name is the content hash. |
| | S5 | The app watches the folder and shows external edits at once. |
| | S6 | The SQLite index is a cache. You can delete it and lose no data. |
| | S9 | Git auto-commit of the vault on the Mac. |
| Editor | E1 | Blocks: text, Heading 1–4, lists, to-do, toggle, quote, callout, divider, code, image. |
| | E2 | The `/` menu inserts blocks. |
| | E3 | Markdown shortcuts change the block type as you type. |
| | E4 | The `⋮⋮` handle moves blocks and opens the block menu. |
| | E5 | Inline marks: bold, italic, underline, code, strikethrough, link, text and highlight colour. |
| | E6 | Undo and redo across blocks. |
| | E7 | Multi-block selection. Then indent, move, delete, or change the type. |
| | E8 | A format toolbar on text selection. |
| | E9 | Simple Markdown tables, edited as a grid. |
| | E10 | Syntax highlighting in code blocks. |
| | E11 | Toggle headings. |
| | E19 | Table editing: Tab between cells, auto-align, sort a column. |
| Links | L1 | `[[Page]]` links with autocomplete. |
| | L2 | A backlinks panel on each page. |
| | L3 | A page rename updates all links to it. |
| Databases | D1 | A database is a folder with a `_db.yml` schema. Each row is a page. |
| | D2 | Property types: text, number, select, multi-select, date, checkbox, URL, relation. |
| | D3 | Table and board views. |
| | D4 | Filter, sort, and group in each view. |
| Navigation | N1 | A sidebar page tree. Drag to nest and reorder. Delete moves a page and its child pages to the macOS Trash. A delete that comes through sync also goes to the macOS Trash. The iPhone has no system trash: you restore a page on the Mac. |
| | N2 | Quick find (`⌘P`): fuzzy title search and full-text search. |
| | N3 | Favorites in the sidebar. |
| | N4 | Back and forward. |
| | N17 | Find in page (`⌘F`). |
| | N18 | Shortcut help: a list of the keyboard shortcuts. |
| | N19 | Open a page in a new window. |
| Appearance | P1 | Light, dark, and system themes. |
| Sync | Y1 | Sync between Mac and iPhone through one S3 bucket, with no server. You set up the phone with a setup code: copy it on the Mac and paste it on the phone. The phone downloads an image when you open its page. |
| | Y2 | Encrypt each file on the device before upload, from the first upload. The bucket shows no file names. |
| | Y3 | Three-way merge on conflict. If the merge fails, keep both files and show a banner. |
| | Y4 | A sync status indicator: synced, syncing, offline, error. |
| Agents | A1 | `mind mcp` tools: search, read, list, create, append, update, move, set properties, query database, backlinks, daily note. |
| | A3 | Agent writes go through `mind-core`. The open app shows each change at once, and you can undo it. |
| | A4 | Permission modes for each vault (read-only, ask before write, full write) and a folder allow list. In "ask before write" mode, a write fails when the app is closed. |
| | A5 | A `mind` CLI with the same verbs as A1. |
| | A6 | Each agent edit has an author tag. The page marks the changed blocks. |

### 3.2 Should-Have (backlog, first after v1)
| Area | Features |
|---|---|
| Vault | S7 Trash for 30 days · S8 Page version history · S13 Export a page to PDF or HTML |
| Editor | E12 Table of contents block · E13 Page icon and cover · E14 Outliner keys (move, fold, zoom into a list item) · E15 Paste web content as blocks · E20 Columns · E21 Synced block |
| Links | L4 Block links and embeds (a link adds a `^id` to its target block) · L5 Tags and a tag browser · L6 Unlinked mentions · L7 Hover preview · L8 Aliases · L9 Date mentions and natural-language dates |
| Databases | D5 Row templates · D6 Query block in any page (as Dataview and Bases) · D7 Inline database · D8 List view · D9 Calendar view |
| Tasks | T1 Daily note (`⌘⇧D`) from a template · T2 Due date and priority on to-dos · T3 Global task view · T4 Roll over open to-dos · T5 Calendar sidebar |
| Navigation | N5 Command palette with custom hotkeys · N6 Templates with variables · N7 Tabs · N8 Side peek and center peek · N9 Recent pages · N10 Outline panel · N11 Search operators |
| Capture | C1 iOS share sheet to the inbox · C2 Global quick-capture window on the Mac |
| Agents | A2 MCP resources: each page at `mind://<path>`, each schema at `mind://<db>/_schema` |
| Visual | V2 Excalidraw drawings · V3 Mind map of a page |
| Appearance | P2 Font, width, and text-size settings |
| In-app AI | I1 Chat sidebar (`⌘;`) that searches, reads, and edits · I2 Chat backends: your API keys, Amp, or Claude Code · I3 Citations as numbered chips · I4 Chat history · I5 `@` mentions as context · I6 Tool-call rows with "Show changes" · I7 Undo an AI turn · I8 Approval prompts for risky tools · I9 Edit with AI on a selection · I10 Quick actions (improve, shorten, fix, summarise, translate) · I11 `Space` on an empty block opens AI · I12 Model picker · I13 Local semantic search |

### 3.3 Nice-to-Have (after v1)
| Area | Features |
|---|---|
| Vault | S10 Notion import · S11 Multiple vaults · S12 Linter on save |
| Editor | E16 Spell check · E17 Math · E18 Mermaid diagrams · E22 Buttons block · E23 PDF viewer · E24 Web bookmark block · E25 Focus mode · E26 Word count |
| Links | L10 Local graph · L11 Global graph · L12 Breadcrumbs |
| Databases | D10 Gallery view · D11 Timeline view · D12 Formulas · D13 Rollups · D14 Chart view · D15 Form view · D16 Sub-items and dependencies · D17 Automations |
| Tasks | T6 Recurring tasks · T7 Weekly and monthly notes · T8 Day planner · T9 Reminders |
| Navigation | N12 Split panes · N13 Start page · N14 Saved workspaces · N15 Folder icons and colours |
| Capture | C3 Web clipper · C4 Voice capture on iOS · C5 iOS widget · C6 Readwise and Kindle import |
| Visual | V1 Canvas · V4 Spaced-repetition flashcards |
| Appearance | P3 Custom theme tokens |
| Platforms | Y5 Face ID lock on iOS · Y6 Android · Y7 Windows and Linux |
| Agents | A7 Agent audit log · A8 `repo:` property links notes to a code repository |
| In-app AI | I14 Ask, Plan, and Research modes · I15 Related notes · I16 Quick answer in quick find · I17 AI block · I19 Autofill properties · I20 Custom agents with triggers · I21 Agent memory page · I22 MCP client · I23 Web search tools · I24 Token and cost tracking · I25 AI on iOS · I27 Image generation |

Cut: T10 Kanban file (the board view does this), N16 Templater scripting, V5 Slides, P4 Vim mode, Y8 Web publishing, I18 Prompt library, I26 Meeting notes.

## 4. Technical Constraints

- **Notion behaviour first.** The editor behaves as the Notion editor does. Markdown is the storage only. Where the two conflict, Notion behaviour wins.
- **Files are the truth.** Pages are Markdown with YAML front matter. Another Markdown editor shows all text and links. `04-tech-plan.md` section 2 gives the file form of each Notion feature that Markdown does not have.
- **One core.** The Rust crate `mind-core` holds storage, parsing, editing rules, undo, index, search, sync, and AI calls. Each platform has a native UI: GPUI on the Mac, UIKit and SwiftUI on iOS.
- **Offline first.** All non-AI features work with no network.
- **No server.** Sync uses one S3 bucket. Files are encrypted on the device, and keys stay in the Keychain. The key goes from the Mac to the iPhone in a setup code that you copy and paste. Keep a copy of the code in your password manager.
- **Privacy.** No telemetry. No network call unless you turn on sync or AI.
- **Data safety.** Write files atomically. Save unsaved edits within 1 s.
- **Agent safety.** Through `mind mcp` and the `mind` CLI, an agent cannot delete files, and a write outside the allowed folders fails. These rules do not stop an agent that uses a shell. Git auto-commit (S9) lets you restore the vault after such a change. Tool results are untrusted data.
- **Performance.** 120 fps at 120 Hz on a 10,000-block page: 95% of frames are less than 8.3 ms. From a key event to the submitted frame < 8 ms. Render only the visible blocks.

The stack, file format, milestones, and risks are in `04-tech-plan.md`.

## 5. Design Standard Summary

Mind looks like Notion: calm, flat, and content-first. Warm greys frame a single reading column. Blue is the only accent, and content colours are for your blocks only. Controls stay hidden until you hover, and light and dark modes are equal. `03-design-standard.md` gives the values. Its section 7 lists the values that are still open.

## 6. Success Criteria

| # | Criterion | How to check |
|---|---|---|
| 1 | Mind is your only notes app for 30 days in a row. | Keep a log. No note goes to another app. |
| 2 | You lose no edits in those 30 days. | S9 commits the vault to Git. Look in the diffs for missing or reverted text. |
| 3 | During scroll, typing, and block drag on a 10,000-block page, 95% of frames are less than 8.3 ms. A key event gives a submitted frame in < 8 ms. | macOS frame meter on a ProMotion display. A timing log in the app for key events. |
| 4 | Cold start < 800 ms. Quick find < 50 ms on 50,000 pages. | Time it on a generated test vault. |
| 5 | An edit on the Mac shows on the iPhone ≤ 5 s after you open the app, with no manual refresh. | Edit on the Mac, open the phone, time it. |
| 6 | Claude Code and Amp each create, edit, and query pages through MCP. Each write shows in the open app, and you can undo it. | Run one task with each agent with the app open. Undo each edit. |
| 7 | An agent write through MCP outside the allowed folders fails. | Set an allow list and ask an agent to write outside it. |
