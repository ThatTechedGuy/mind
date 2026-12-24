# Mind: rules for all work in this repository

Mind is a notes app for one person. The Mac app is Rust and GPUI. A SwiftUI iPhone app will use
the same Rust core. These rules apply to people and to agents. The product is in
`docs/01-prd.md`, and the look of the app is in `docs/02-design-standard.md`.

## Crates and where code goes

- `mind-editor`: the text model (`Document`, `Op`, `Caret`, `Selection`, `History`). No I/O and
  no UI code. It has `model` (blocks, styles, the document, ops, and undo), `cursor` (the caret
  and the selections), `rules` (what a key or a command does), and `code` (the languages and
  colours of code).
- `mind-core`: the database and all the rules of the data: queries, saves, order keys, dates,
  and search. No UI code. It has `database` (the database thread and the migrations) and one
  folder for each feature, such as `pages` and `people`. A feature has `service.rs` (the API
  that the apps call), `model` (its types), `rules` (rules with no SQL), and `storage` (the SQL
  of the larger calls). A small feature, such as `people`, keeps its files in one folder.
- `mind-ffi`: the BoltFFI bindings of the core for the iPhone app, in one file. Write
  `Result<T, MindError>` in full, because BoltFFI does not accept a `Result` alias.
- `mind-cli`: the `mind` program for AI assistants: commands of Terminal, and an MCP server. It has
  only input, output, and the texts for an assistant. `actions/table.rs` lists each action one time,
  and gives the command and the tool. The core checks the access of an assistant, not this crate.
- `mind-webview`: a WebKit web view in a GPUI window, behind a safe API. It knows GPUI and
  WebKit, and nothing of the notes. It is the only crate that can use `unsafe`, and each
  `unsafe` block has a `// SAFETY:` comment that tells why the call is correct. `wry` is its
  dependency only on macOS, thus the tests on Linux do not build WebKit.
- `mind-mac`: only drawing and input. It has `theme` (tokens), `components` (stateless parts),
  `containers` (views with state), `services` (work that is not drawing), and `app` (start,
  commands, and menus).

A rule that the iPhone app also needs goes into `mind-core` or `mind-editor`, not into
`mind-mac`. Before you add a function to `mind-mac`, ask: "Must the iPhone app do this also?"
If yes, put it in the core, and expose it in `mind-ffi` when the iPhone app needs it.

## Architecture

Dependencies go in one direction only. A lower layer never uses a higher layer.

- Crates: `mind-mac`, `mind-cli`, and `mind-ffi` use `mind-core`, and `mind-core` uses `mind-editor`.
  Only `mind-mac` uses `mind-webview`, and `mind-webview` uses no other crate of Mind.
  `mind-core` and `mind-editor` never use GPUI, BoltFFI, or an app crate.
- In `mind-mac`: `app` uses `containers`, `containers` use `components` and `services`, and
  all of them use `theme`. A component never uses a container or a service.
- In `mind-editor`: `rules` uses `cursor`, `cursor` uses `model`, and `model` uses `code`.
- In a feature of `mind-core`: `service.rs` and `storage` are one layer, because `storage`
  adds methods to the service. They use `rules` and `model`, and `rules` uses only `model`.
  `rules` never runs SQL.
- Data goes down as props and arguments. Changes go up as events (`EventEmitter`) and
  callbacks. A child never holds a strong handle to its parent: use a `WeakEntity`.
- All writes to the database go through `Database::write`. It gives a change of an assistant to the
  guard, which checks the access and keeps the change for Undo. A new table with data of the user goes
  into `TABLES` in `assistants/guard/mod.rs`. The one exception is `sync::Syncer`: it writes the changes
  of the other devices through its own connection, thus the app never waits for the network, and sees
  these changes as those of another program. Its thread for the full copies also has its own connection,
  and writes only `sync_log`. No assistant uses them.
- Another program can change the notes while the app is open. `services/library/outside.rs` finds the
  change and loads the pages, the notes, and the databases again.
- State that several windows share, such as the notes and the open notes, has one owner in
  `services` (`Library`, `Note`). A view asks the owner for a change, and the owner tells all
  the views. A view never changes shared data directly.

## Separation of concerns

Each kind of work has one place:

| Work | Place |
|---|---|
| Rules of the text: edits, carets, undo | `mind-editor` |
| Rules of the data: SQL, saves, order keys, dates, search | `mind-core` |
| Shared app state, disk, clipboard, alerts, preferences | `mind-mac/services` |
| State of a view and its events | `mind-mac/containers` |
| Drawing from props | `mind-mac/components` |
| Colours, sizes, fonts | `mind-mac/theme` |

- A view never writes SQL, builds a save, or sorts data that the core can sort.
- A component never reads a global other than `Theme`, and never saves anything.
- A function does one job. When you describe it with "and", split it.

## SOLID, in the way of this repository

Rust has no classes. These are the rules that SOLID gives here:

- **Single responsibility:** each crate, module, file, type, and function has one reason to
  change. A file with many jobs becomes a folder with one file for each job.
- **Open for extension, closed for modification:** a new case is a new entry, not a change to
  the callers. A new theme is a new `static` in `theme/registry`. A new edit is a new `Op`
  variant with its exact inverse. A new command is a new action in `app/commands.rs`. Use
  `match` with no `_` arm on these enums, thus the compiler finds each place to update.
- **Liskov substitution:** each value of a type keeps the contract of the type. Each `Op`
  has an exact inverse, each `Default` is a valid value, and each `PageBatch` is in the
  order of its query.
- **Interface segregation:** a component gets only the data that it draws and the callbacks
  that it calls (`OnClick`, `OnPick<T>`), not an entity or a whole service.
- **Dependency inversion:** a type gets what it needs from its caller, such as `Note::new`
  with a `PagesService`. Do not reach for a global, except `Theme` and `Preferences`. Add a
  trait only when a second implementation exists, such as a test fake that a test needs.
  Never add a trait for one implementation.

## Files and structure

- A file has at most 500 lines. Split a larger file by job, such as "caret moves" and "edits",
  never by line count only. A view with many jobs becomes a folder: `view/mod.rs` and one file
  for each job, each with `impl View` and `pub(super)` methods.
- Each crate groups its files in folders by concern, as in "Crates and where code goes". Do
  not put many files with different jobs in one folder. A new file goes into the folder of its
  job, and a new kind of job gets a new folder.
- A folder is a module with a `mod.rs`. The `lib.rs` of a library crate re-exports its public
  types and modules, thus the paths of the API do not show the folders, and a move inside the
  crate does not change the API.
- Each file starts with a `//!` comment of three lines or more: `What:`, `Why:`, and `How:`.
- The `What:` line starts with "This file is responsible for" and goes on in ASD-STE100: short
  sentences, one idea in each. It tells what the file does now. CI checks the start of the line.
- Do not add a trait, factory, or wrapper that has only one implementation.
- Do not add a helper that only one place uses, unless it removes real complexity.

## Components: modular and reusable

- A component is a `RenderOnce` type or a function. It gets data and callbacks (`OnClick`,
  `OnPick`) as props, and it does not keep state or call a service.
- Reuse first. Before you make a component, look in `components/`, such as the controls in
  `components/controls.rs`. When one is near, give it a new prop. Do not copy it.
- When two views need the same part or the same behaviour, it goes into one place that both
  use, such as `PageList` for the lists that load in batches and `popup_side` for the menus.
  Two copies that must change together are a bug that waits to happen.
- A component knows nothing about the screen that uses it. Name it and its props for what it
  draws (`TabBar`, `UndoToast`), not for its first user.
- Split a component when it gets big. The signs: its render function is longer than one
  screen (about 80 lines), it draws two or more parts that can stand alone, or another view
  needs one of its parts. Each part becomes its own component with its own props, in the
  same file, or in a new file when the file gets near 500 lines.
- A container with many jobs becomes a folder, as `editor/`, `tabs/`, and `library_screen/`
  are, with one file for each job.

## Design tokens

- All colours come from the `Palette` of the theme. All sizes come from `theme/spacing.rs` and
  `theme/typography.rs`. Do not write a colour or a `px(...)` size in a view.
- A size is in rems, written with `dp(pixels at 100%)`, thus ⌘+ and ⌘− zoom it. Use
  `Theme::to_px` or `Rems::to_pixels(window.rem_size())` where an API needs pixels.
- Only the window size and the place of the macOS window buttons are in pixels, because macOS
  does not zoom them.

## Performance

- The window draws at 120 fps. Draw only what is on the screen (`list`, `uniform_list`).
- The database works on its own thread. A view never waits for the disk.
- One user action writes in one transaction.
- No search in a list inside a loop over a list (O(n²)): use a `HashSet`, a `HashMap`, or a
  binary search on a sorted list.
- Measure a speed claim with a release build before you report it. Keep small benches in
  `.amp/in/orb-backup/`, not in the repository.

## User experience

- Each write that fails shows an alert through `services/alert.rs`. Never swallow an error,
  and never show "No pages yet" when a load failed.
- A command that removes data has Undo, such as Move to Trash.
- The UI must work at each zoom from 80% to 150%, in the smallest window (720 × 480).
- Add a keyboard shortcut only when the owner approves it. The list is in
  `app/commands.rs`.

## Tests and checks

- Before each commit, all three must pass:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo test --workspace --locked`
- The end-to-end tests of the Mac app (`crates/mind-mac/tests/e2e`) run headless on Linux.
  They click and type as the user does. No Mac is necessary.
- The end-to-end tests of `mind` (`crates/mind-cli/tests/e2e`) run the real program, also next to the
  real app.
- A bug fix gets one test that fails without the fix. Check that it fails.
- Logic that sorts, parses, or saves data, such as order keys and undo, gets a test with many
  random cases.
- Test what the user sees or what the database keeps, not private helpers.

## Writing

- Comments, docs, and commit messages use simple English, about 80% of ASD-STE100: short
  sentences, one idea in each, the active voice, and common words.
- A known limit that is a decision gets a `shortcut:` comment that names the limit and when
  to change it.

## Delivery

- Commit and push only when the owner approves it.
- After a push, watch CI and fix each failure that the change caused.
