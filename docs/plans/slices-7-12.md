# Slices 7 to 12: plan

This plan covers the last feature slices before v1. `docs/01-prd.md` says what the product does,
`docs/02-design-standard.md` says how it looks, and `AGENTS.md` has the code rules. When this
plan and those files differ, this plan wins for slices 7 to 12 only.

## Order

| Slice | Needs | Runs with | Complexity | Effort |
|---|---|---|---|---|
| 7 Find and link | 1–6 | 9, 12a | High | high |
| 9 Databases | 1–6 | 7, 12a | High | high |
| 12a iPhone base | 1–6 | 7, 9 | High | high |
| 8 Safe and open | 7 | 9, 12a | Medium | medium |
| 10 AI assistants | 7, 8, 9 | 12a | High | high |
| 11 Sync | 10 | 12a | High | high |
| 12b iPhone features | 11, 12a | none | High | high |

Slice 8 waits for Slice 7, because both change the save of the blocks, the main window, and the
commands. Slice 9 is mostly new folders, thus it runs next to Slice 7. Slice 10 must reach all the
features, and it makes the reload after a change from outside the app. Slice 11 uses that reload.
Slice 12 has two parts. The base needs only slices 1 to 6 and is in new folders. The features need
all the other slices. At most three slices run at once.

## Shared decisions

These are the interfaces between the slices. A slice that must change one asks the orchestrator.

1. **Page link.** A link to a page is a styled span with the address `mind://page/<uuid>`. The
   rules of the address are in `mind_editor::link`. The text of the span is the title of the page.
2. **A database is a page, and a row is a page inside it.** `parent_id` of a row is the page of
   the database. Thus Trash, favourites, search, links, history, and sync work for rows with no
   second copy of the code. The sidebar does not show the rows.
3. **Rows that sync can copy.** Each new table has a UUID key, or a key made of UUIDs. No table
   refers to a `rowid`. All the writes go through a service of `mind-core`.
4. **Schema versions.** Each slice adds one script at the end of `STEPS`. The slice that merges
   second moves its script to the end when it rebases. No slice changes a merged script. A test
   opens a file of schema 10 with data in it.
5. **Author of a change.** History keeps the author of each version. No author means the user. An
   assistant gives its name, such as "Claude Code".
6. **Changes from outside.** Slice 10 makes one way to tell the app that another program changed
   the database. The app then loads the tree and the open notes again, and keeps the unsaved text
   and the caret. Slice 11 uses the same way.
7. **Sync merges rows, not a CRDT.** See Slice 11.

## Slice 7: Find and link

**Scope.** `⌘P` finds titles and text. `⌘F` finds text in the open page. `[[` makes links to
pages, each page shows its backlinks, and a rename changes the text of the links.

**Acceptance criteria**
- `⌘P` opens the search window. It finds titles and text, with near matches: a typing error of one
  letter in a word of four letters or more still finds the page, in titles and in text. A text match
  shows the line that matched. The answer takes less than 50 ms with 50,000 pages.
- `⌘F` opens a find bar over the page. It shows the count and the current match, marks all the
  matches, and goes to the next and previous match with Enter and ⇧Enter. Esc closes it and gives
  the focus back. It finds text in closed toggles and hidden tabs, and opens them. It is fast in a
  page of 10,000 blocks.
- `[[` opens a menu of page titles that match the typed text, with "New page" for a title that is
  not there. ↑, ↓, Enter, Esc, and a click work as in the slash menu.
- A click on a page link opens the page in Mind. A link to a page in the Trash looks different and
  tells the user.
- A page with backlinks shows them under its title, closed at first. A click opens the page.
- A rename changes the text of each link to the page, in open notes and in closed notes. A link
  whose text the user changed keeps its text. One rename does not write at each key.
- A page inside a page shows as a link block in the parent only if this stays small. If not, log it.

**Files.** `mind-editor`: `model/style/link`, a new rule file for `[[`. `mind-core`:
`pages/storage/search.rs`, a new `links` part, one schema version. `mind-mac`: `search_window`,
`main_window/commands`, `app/commands`, new files in `containers/editor` for the find bar and the
link menu, new components.

**Crates.** None expected. Use the FTS5 trigram tokenizer of SQLite or `nucleo-matcher`, which are
there.

**E2e tests.** Quick find with a typing error and a text match; find in page with hidden blocks;
`[[` with a pick, a new page, and Esc; backlinks; a rename with the target open and closed; a link to
a page in the Trash; no result; a failed write.

## Slice 8: Safe and open

**Scope.** Page history with restore, the Trash screen, a new window, and the list of keyboard
shortcuts. The Trash screen comes from Slice 6: the build sequence asks for it and no slice had it.

**Acceptance criteria**
- Mind keeps old versions of each page: its title and its blocks, with styles, files, and depths.
  Edits that are close together are one version. The history of a page that changes each day stays
  small: old versions get thinner, and a file of a version is not removed while the version needs it.
- "Page history" in the page menu shows the versions by time, with a preview. "Restore" puts the
  version back. It first keeps the current text as a version, thus a restore can be undone.
- A save does not get slower than 8.3 ms on the UI thread, and the cost on the database thread is
  measured before and after.
- The Trash screen shows the pages in the Trash with search, Restore, and "Delete for ever", which
  asks first. Mind removes a page after 30 days in the Trash, and the screen tells this.
- File → New Window opens a window. The page menu opens the page in a new window. All the windows
  show each change at once.
- Help → Keyboard Shortcuts shows all the shortcuts from the one list in `app/commands.rs`. It has
  no shortcut of its own, because the owner approved none.

**Files.** `mind-core`: new `history` folder, `pages/storage/{blocks,trash}.rs`, one schema version.
`mind-mac`: new containers for the history and the Trash, `page_menu`, `main_window`, `app/commands`.

**Crates.** None expected.

**E2e tests.** Edit, restore, and undo of the restore; a restore while a second window shows the
page; restore from the Trash with the pages inside; delete for ever with Cancel and with OK; the
30-day removal with a set clock; the new window; the shortcut list; empty and failed states.

## Slice 9: Databases

**Scope.** Databases with eight field types, a table view, a board view, filter, sort, and group.

**Acceptance criteria**
- The user makes a database from `+` in the sidebar and from `/database`, which makes a page
  inside the page.
- Field types: text, number, one choice, many choices, date, checkbox, web link, and link to a page
  in another database. The user adds, renames, changes the type of, hides, moves, and removes a
  field. A change of type keeps the values that fit, and tells when values go.
- The table view edits a cell in its place, with the keys of a spreadsheet. The board view shows the
  cards in columns of one choice, and a drag to a column changes the value.
- Each view keeps its own filter, sort, and group. A database has many views, with names.
- A row opens as a page, with its fields under the title, in the tab or in the side peek.
- A change of a field, a row, or a view has Undo.
- A database of 10,000 rows scrolls with frames under 8.3 ms, and a filter or a sort of it answers
  in less than 50 ms.
- Copying values and pasting them into cells works for text.

**Files.** `mind-core`: new `databases` folder (`model`, `rules`, `storage`, `service.rs`), one
schema version. `mind-mac`: new `containers/database` folder, new components, `tabs/opening`,
`sidebar/create`, `slash`, `theme/spacing`. Rules of filter, sort, group, and change of type are in
`mind-core`, because the iPhone app needs them.

**Crates.** None expected. `jiff` is there for the dates.

**E2e tests.** One for each field type with an edit and a reload; filter, sort, and group; the board
drag; a change of type that loses values; the relation; a row as a page; Undo; empty, loading, and
failed states; keys only.

## Slice 10: AI assistants

**Scope.** A `mind` command and an MCP server, thus Claude Code and Amp can do what the user can.

**Acceptance criteria**
- `mind` has commands for pages, blocks, links, favourites, Trash, history, databases, and settings.
  `mind mcp` gives the same as MCP tools on stdin and stdout. Each command can print JSON. Page text
  goes in and out as Markdown, and the parts that Markdown cannot hold are not lost by an edit.
- One table lists each action of the user and its tool. A test fails when the MCP tools and the
  commands differ.
- With Mind open, each change shows in the app in less than 1 s, with no lost text and no moved
  caret. A change to a note with unsaved text keeps both changes.
- Mind shows which assistant made a change: in the page history, in a bar with Undo, and as a mark
  on the changed blocks until the user looks at them. Undo takes back one change of an assistant.
- Settings → Assistants sets the access: only read, ask before each change, or change freely, and
  the pages in which assistants can write. In "ask" mode a change fails when Mind is closed. The
  core checks the access, not the command. An assistant cannot change its own access.
- An assistant can move a page to the Trash and restore it. It cannot delete for ever.
- Settings shows the text to add Mind to Claude Code and to Amp. Mind does not change their files.

**Decision.** The PRD says that assistants cannot delete. The newer build sequence says that they can
do all that the user can. Thus Trash is allowed, because Undo and Restore take it back, and the
default is "change freely". The PRD's three modes and allowed pages stay.

**Files.** New crate `mind-cli` (the `mind` program). `mind-core`: new `assistants` folder and
a Markdown part, one schema version. `mind-mac`: `services/library` for the reload, `services/note`,
`settings`, new components. `release.yml` puts the program in Mind.app.

**Crates.** `rmcp` (the official MCP library) and `clap`, only in `mind-cli`. A Markdown reader such
as `pulldown-cmark` for the core.

**E2e tests.** The real `mind` program against a database that the real app has open: create, change,
move, filter, Trash, and Undo; an edit during unsaved typing; each access mode; a page out of the
allowed pages; two writers at once; bad input; the MCP handshake and a call of each tool.

## Slice 11: Sync

**Scope.** Encrypted sync between devices through the user's own S3 bucket, with a setup code.

**Decision: merge, not a CRDT.** The data is rows: pages, blocks, fields, and values. Mind keeps for
each row the version that the devices last agreed on. For two changes of one row, each field takes
the newest change, and the text of a block gets a three-way merge. When the two texts change the same
words, Mind keeps both texts in the line, marks the line, and lists it on each device. Only one device
merges each conflict, and the others copy its result, because the merge of Slice 10 does not give the
same result from both sides. A CRDT such as Loro would replace the
storage, the undo, and the history of slices 1 to 10, and would add a large library for one person
with two devices. The change log can feed a CRDT later, thus the choice can be changed.

**Acceptance criteria**
- Settings → Sync takes the address, the region, the bucket, and the keys, and makes a setup code.
  The code on a second device is enough to start. The keys and the code are in the Keychain, and
  never in the database, in a log, or in a screenshot.
- All the data on S3 is encrypted and authenticated with a key that only the setup code has. Names of
  objects do not show titles. Changed, removed, repeated, or old objects are found, or cannot do harm.
- Changes combine without loss for: other pages, other blocks, the same block, a move and an edit, a
  removal and an edit, a move that makes a loop, a database field, and files. Two devices get the
  same data in any order of the changes. A test with many random cases proves this.
- The clock of a device can be wrong, and the result is still the same on all devices.
- Sync runs on its own thread. It never blocks an edit. After a break it goes on where it stopped,
  and a crash at each step loses nothing.
- An icon shows synced, syncing, offline, or error, with the reason and "Try again".
- With both apps open, a change shows on the other device in less than 5 s.
- Mind goes online for sync only when the user turned it on.

**Storage.** Amazon S3, Cloudflare R2, or another storage with the S3 requests that refuses a second
write of a name (`If-None-Match: *`). iCloud waits, because it needs the paid membership of Apple.

**Files.** `mind-core`: the folder `sync`, and schema versions 15 to 18. `mind-mac`: `settings`, a sync
icon in the sidebar, `services` for the Keychain. The format of the log is in the comments of
`sync/log/entry.rs` and `sync/log/copy/mod.rs`.

**Crates.** `rusty-s3` to sign and `ureq` to send, because they need no async runtime.
`chacha20poly1305` and `sha2` for the encryption, both of RustCrypto. `security-framework` for the
Keychain. The merge of Slice 10 joins the texts.

**E2e tests.** Two real apps with an S3 server in Docker on this Mac, and with a small S3 server in
the test program for CI, which has no Docker. Cases: the setup code, both ways, offline and back, the
same block, wrong code, wrong keys, full stop during an upload, and damaged objects.

## Slice 12: iPhone

**Scope.** A SwiftUI app on the Rust core with all the features that are not "Mac only".

**12a, the base.** The Xcode project (`xcodegen`), the Swift package of `mind-ffi`, and the features
of slices 1 to 6: the page tree, favourites, search, the Library, Trash with Undo, the page view with
all the kinds of blocks, the editor with typing, styles, undo, and the block menu, and light and dark.

**12b, the features.** Links and backlinks, history, the Trash screen, databases with both views, and
sync with the setup code and the icon.

**Acceptance criteria**
- The app builds with one script and runs in the iPhone 18 Pro Max simulator. The rules come from
  `mind-core` and `mind-editor`. Swift only draws and takes input.
- The user can do each must-have of the PRD that is not "Mac only". A long press or a tap takes the
  place of hover. Text fields use 16 px or more.
- A page of 10,000 blocks scrolls smoothly, and typing does not wait for the disk.
- Text is saved within 1 s, and also when the app goes to the background.
- VoiceOver reads each control, and Dynamic Type does not break the layout.
- With sync, a change on the Mac shows on the iPhone in less than 5 s after the app opens.
- CI builds the app and runs its tests, if a run stays under 20 minutes. If not, log why.

**Files.** New `ios` folder. `mind-ffi` becomes a folder with one file for each job.

**Crates.** None new. `boltffi_cli` is a build tool, with the version of `boltffi`.

**E2e tests.** XCUITest in the simulator on the real core, one for each main flow, and the failure
cases: a full disk, a newer schema, a wrong setup code, and offline.

## Standards

- **Code.** SOLID, small modules, and readable names. A comment tells why, not what. `AGENTS.md` has
  the full rules. CI checks the `//! What:` line.
- **Dependencies.** Use a well-kept, widely used crate in place of custom code. Before you add one,
  check its care, licence, and its cost in build time and program size. Tell this in the PR.
- **Performance.** Never block the UI thread. No needless allocation or clone. Measure each hot path in
  a release build, and give the numbers before and after. Do not commit the benches.
- **UX.** Smooth, and the same look as the rest. Cover loading, empty, error, keyboard, and focus. Add
  no keyboard shortcut other than `⌘P` and `⌘F`, which the build sequence names. Keys inside a
  field or a menu, such as Enter and Esc, are not shortcuts.
- **Writing.** Simple English, about 80% of ASD-STE100. PR titles and text are short.

## Definition of done, for each slice, in this order

1. The acceptance criteria are done.
2. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and
   `cargo test --workspace --locked` pass.
3. E2e tests cover the main flow and the key failures on the real app. Only outside systems are
   mocks. Use one e2e test for each step, and few unit tests.
4. A strict ponytail audit in ultra mode, of the change and the code that it touches. A subagent that
   did not write the code does a separate review of the quality.
5. Fix each valid finding, then do steps 2 to 4 again until they are clean. Give the reason for each
   rejected finding in the PR.
6. Open a PR with a summary, the decisions, the evidence of the tests, and screenshots.
7. The orchestrator merges when the checks are green, and runs the full tests on main again.

Never skip, weaken, or remove a test to get a pass. Never force-push main. A test that fails
sometimes is a bug: find its cause.

## Rules for this machine

- **The owner's notes.** The app and the `mind` program open `$HOME/Library/Application Support/Mind`.
  That is the real notes database. Start each of them with `HOME` set to a new temporary folder.
  Never open, copy, or migrate the real one.
- **One worktree for each slice.** Do not change the main checkout or the worktree of another slice.
  Add files by name, not with `git add -A`.
- **Shared Mac.** Up to three slices build at once: use `CARGO_BUILD_JOBS=5`. Before you use the screen
  or the simulator, make the folder `/tmp/mind-screen.lock` with `mkdir`, which fails when another
  slice has it. Remove it after. Put your slice name in it.
- **Secrets.** Never print, commit, or take a picture of a key. Test keys are for the test server only.
- **Usage resets.** Only the orchestrator can use one.

## Screenshots

- Take a picture of only the window of the app: `screencapture -x -o -l <window id>`. For the iPhone:
  `xcrun simctl io <device> screenshot`.
- Use made-up notes. At its first start, Mind takes the full name of the Mac account as the name of the
  user. Set another name, such as "Sam Lee", in the test database before the app starts.
- Look at each picture before you commit it. This repository is public. Remove a picture that shows a
  notification, a credential, personal data, or another app.
- Save to `docs/screenshots/slice-<n>/` with names that tell what they show.

## Decisions and blockers

- For a choice that is not clear, take the simplest one that can be changed later. Log it in the PR.
- When something needs the owner, such as a key, a payment, an account, or a permission of macOS, do
  not go around it. Tell the orchestrator what you tried and what the owner must do, and go on.
- After three attempts that are really different, it is a blocker. Finish the rest behind an interface
  or a mock, and leave the PR as a draft.
- `docs/plans/progress.md`, `blockers.md`, and `morning-report.md` belong to the orchestrator. A slice
  does not change them.
- Commit and push small steps that work.
