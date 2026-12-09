# Mind: rules for all work in this repository

Mind is a notes app for one person. The Mac app is Rust and GPUI. A SwiftUI iPhone app will use
the same Rust core. These rules apply to people and to agents. The product is in
`docs/01-prd.md`, and the look of the app is in `docs/02-design-standard.md`.

## Crates and where code goes

- `mind-editor`: the text model (`Document`, `Op`, `Caret`, `Selection`, `History`). No I/O and
  no UI code.
- `mind-core`: the database and all the rules of the data: queries, saves, order keys, dates,
  and search. No UI code.
- `mind-ffi`: the BoltFFI bindings of the core for the iPhone app. Write
  `Result<T, MindError>` in full, because BoltFFI does not accept a `Result` alias.
- `mind-mac`: only drawing and input. It has `theme` (tokens), `components` (stateless parts),
  `containers` (views with state), `services` (work that is not drawing), and `app` (start,
  commands, and menus).

A rule that the iPhone app also needs goes into `mind-core` or `mind-editor`, not into
`mind-mac`. Before you add a function to `mind-mac`, ask: "Must the iPhone app do this also?"
If yes, put it in the core, and expose it in `mind-ffi` when the iPhone app needs it.

## Files and structure

- A file has at most 500 lines. Split a larger file by job, such as "caret moves" and "edits",
  never by line count only. A view with many jobs becomes a folder: `view/mod.rs` and one file
  for each job, each with `impl View` and `pub(super)` methods.
- Each file starts with a `//!` comment of three lines or more: `What:`, `Why:`, and `How:`.
- A component is a `RenderOnce` type or a function. It gets data and callbacks (`OnClick`,
  `OnPick`) as props, and it does not keep state or call a service. Use an existing component
  before you make a new one, such as the controls in `components/controls.rs`.
- Do not add a trait, factory, or wrapper that has only one implementation.
- Do not add a helper that only one place uses, unless it removes real complexity.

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
