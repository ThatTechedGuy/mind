# Mind — Technical Plan

Version 1.0 · 2026-12-06

This plan tells how to build the product of `01-prd.md`. The tasks and their order are in `05-build-plan.md`. To make the diagrams again, run `python3 docs/diagrams/build.py`.

## 1. Stack

![System](diagrams/1-system.svg)

All logic is in `mind-core`. Each app has only its editor view, its input handlers, and its layout.

| Need | Choice | Why |
|---|---|---|
| Mac UI | gpui-kit 0.12 with the `gpui-fast` feature | It draws on the GPU. It draws only the changes. |
| Mac editor | The block editor of Mind, on the text input and the virtual list of gpui-kit | No library gives this editor. |
| iPhone UI | One `UITextView` for each block, in a `UICollectionView`. SwiftUI for the other screens. iOS 27 minimum. | Small text views keep long pages fast. |
| Rust–Swift bridge | BoltFFI | It moves data without a copy. |
| Edit model | Plain operations | A CRDT is not necessary for one user. |
| Markdown | `comrak` 1.3 | It reads the Obsidian forms and it writes Markdown. |
| Page properties | `yaml-edit` | It keeps the comments and the key order. |
| Text merge | `diffy`, by block and then by word | A merge by line gives too many conflicts. |
| File watch | `notify`, Mac only | On the iPhone, only Mind writes to the vault. |
| History | The `git` command, Mac only | It adds no code to the app. |
| Index and search | SQLite FTS5 (`rusqlite`) | It is one file. `sqlite-vec` can add AI search later. |
| Quick find | `frizbee` with the rank weights in the details below | It finds a title when one letter is wrong. |
| Code colours | `tree-sitter` in the core | It is the fastest. The two devices show the same colours. |
| S3 | `object_store` | It does retries, large uploads, and parallel transfers. |
| Encryption | `age` | It is a complete file format. We design no cryptography. |
| Agent server | `rmcp`, in the `mind` CLI only | It is the official MCP library. |
| Speed tests | Criterion | Stable Rust has no bench tool. |
| After v1 | AI search: `sqlite-vec` and a model. In-app AI: our own Anthropic client, or Amp and Claude Code through ACP. | Make this decision at M5. First compare `model2vec-rs` with ONNX Runtime. |

Details:

- **Cargo.** `gpui-kit = { version = "0.12.0", features = ["gpui-fast"] }`. Do not add `gpui` from crates.io or from Zed.
- **Editor sources.** Use the structure of `gpui-editor-ui`: a model with no UI, and a view on top. Use the block drag of Quiet. The two projects are MIT. Do not copy the icons of Quiet.
- **`comrak` options.** Set these options: tables, task lists, strikethrough, Obsidian block IDs, Obsidian callouts, wikilinks, highlight, and front matter.
- **Languages.** TypeScript, TSX, JavaScript, JSX, HTML, CSS, Rust, C, C++, Java, Kotlin, YAML, JSON, Bash, Python, Go, Swift, SQL, TOML, Markdown, Ruby, PHP, C#, Dockerfile, diff, XML. zsh uses the Bash grammar.
- **Quick find rank.** Multiply the `frizbee` score of a title: prefix match ×1.5, word prefix ×1.25, substring ×1. With more than one term, all terms must match. If no page matches, 60% of the terms must match.
- **Async.** tokio runs only sync and `mind mcp`. The editor path has no async runtime.
- **iPhone selection.** When a text selection goes out of a block, it becomes a block selection.

### Dependency lines

We read the documentation of each library on 2026-12-06. Each version is the newest on crates.io at that date. The full set builds together for the Mac and for `aarch64-apple-ios`. A task adds a line only when its code uses the library.

| Library | Line in `[workspace.dependencies]` | Crate | Notes |
|---|---|---|---|
| gpui-kit | `gpui-kit = { version = "0.12.0", features = ["gpui-fast"] }` | `mind-mac` | It is in the workspace now. |
| BoltFFI | `boltffi = "0.32.1"` | `mind-ffi` | The crate needs `[lib] crate-type = ["staticlib", "cdylib"]` and `boltffi::scaffolding!();` in `lib.rs`. The CLI is `boltffi_cli`. |
| comrak | `comrak = { version = "1.3.0", default-features = false }` | `mind-core` | The default features add the CLI and `syntect`. Each option of the details above is a field of `options.extension`. |
| yaml-edit | `yaml-edit = { version = "0.3.6", default-features = false }` | `mind-core` | |
| diffy | `diffy = "0.5.2"` | `mind-core` | |
| notify | `notify = "9.0.0"` | `mind-core` | Put it below `[target.'cfg(target_os = "macos")'.dependencies]`. |
| rusqlite | `rusqlite = { version = "0.43.0", features = ["bundled"] }` | `mind-core` | The bundled SQLite includes FTS5. |
| frizbee | `frizbee = "0.13.0"` | `mind-core` | |
| nucleo-matcher | `nucleo-matcher = "0.3.1"` | `mind-core`, dev only | Only for the comparison of task 1.8. |
| tree-sitter | `tree-sitter = "0.27.2"` and `tree-sitter-highlight = "0.27.2"` | `mind-core` | |
| object_store | `object_store = { version = "0.14.2", default-features = false, features = ["aws"] }` | `mind-core` | S3 only. It uses `aws-lc-rs` for TLS. |
| age | `age = "0.13.0"` | `mind-core` | An item encrypted for the post-quantum key type is approximately 1.8 KB larger. Measure this before you select the key type for log entries. |
| tokio | `tokio = { version = "1.54.1", features = ["rt", "sync", "time"] }` | `mind-core`, `mind-cli` | `mind-cli` adds `macros`, `rt-multi-thread`, and `io-std`. |
| rmcp | `rmcp = { version = "3.12.1", default-features = false, features = ["server", "macros", "transport-io"] }` | `mind-cli` | A server on stdio. |
| Criterion | `criterion = "0.8.2"` | dev only | |
| proptest | `proptest = "1.12.0"` | `mind-core`, dev only | The fuzzer of task 1.1. The owner approved it in place of `cargo-fuzz`. |

Grammar crates for `mind-core`. Each one loads in `tree-sitter` 0.27.2 and its highlight query compiles.

| Language | Line |
|---|---|
| TypeScript, TSX | `tree-sitter-typescript = "0.23.2"`. Join its query with the JavaScript query. |
| JavaScript, JSX | `tree-sitter-javascript = "0.25.0"` |
| HTML | `tree-sitter-html = "0.23.2"` |
| CSS | `tree-sitter-css = "0.25.0"` |
| Rust | `tree-sitter-rust = "0.24.2"` |
| C | `tree-sitter-c = "0.24.2"` |
| C++ | `tree-sitter-cpp = "0.23.4"`. Join its query with the C query. |
| Java | `tree-sitter-java = "0.23.5"` |
| Kotlin | `tree-sitter-kotlin-sg = "0.4.1"`. The official crate, `tree-sitter-kotlin-ng`, has no highlight query. |
| YAML | `tree-sitter-yaml = "0.7.2"` |
| JSON | `tree-sitter-json = "0.24.8"` |
| Bash, zsh | `tree-sitter-bash = "0.25.1"` |
| Python | `tree-sitter-python = "0.25.0"` |
| Go | `tree-sitter-go = "0.25.0"` |
| Swift | `tree-sitter-swift = "0.7.4"` |
| SQL | `tree-sitter-sequel = "0.3.13"` |
| TOML | `tree-sitter-toml-ng = "0.7.0"` |
| Markdown | `tree-sitter-md = "0.5.4"`. It has a block grammar and an inline grammar. |
| Ruby | `tree-sitter-ruby = "0.23.1"` |
| PHP | `tree-sitter-php = "0.25.2"` |
| C# | `tree-sitter-c-sharp = "0.24.0"` |
| Dockerfile | `tree-sitter-containerfile = "0.9.2"` |
| diff | `tree-sitter-diff = "0.1.0"` |
| XML | `tree-sitter-xml = "0.7.0"` |

## 2. File format and state

The vault folder is the only source of truth. Notion behaviour has priority, and Markdown is only the storage format. Another Markdown editor shows all text and all links.

```
vault/
├─ Page.md             one page, with its properties as YAML at the top
├─ Page/               the child pages of Page.md
│  └─ _order.yml       the manual order of this folder
├─ Tasks/              a database
│  ├─ _db.yml          its schema and its views
│  └─ Buy milk.md      one row is one page
├─ _assets/<hash>.png  attachments
└─ .mind/              favorites and settings (sync moves them)
```

- A name that is not in `_order.yml` comes after the list, in A–Z order.
- We do not use the Obsidian `.base` format, because it has no place for select options and their colours.

Markdown has no form for these items. Mind uses these forms:

| Item | Form |
|---|---|
| Toggle | `> [!toggle]- Title`. The callout body contains the child blocks. `-` shows a closed toggle and `+` shows an open toggle. |
| Toggle heading 1–4 | `> [!toggle-h1]- Title` to `> [!toggle-h4]- Title` |
| Text colour | `<span data-color="red">text</span>`. The colour names are in `03-design-standard.md` section 1.4. |
| Highlight colour | `<mark data-color="yellow">text</mark>` |
| Image caption | The alt text of the image: `![caption](_assets/<hash>.png)` |
| Underline | `<u>text</u>`. Do not use `__text__`, because other editors show it as bold. |
| Markdown with no Mind block (Heading 5–6, HTML, footnotes) | The editor shows a raw block. |

Rule for each save operation: do not change the bytes of a block that the user did not change.

Each device keeps this state in its app support folder. Sync does not move it.

| File | Contents | If you delete it |
|---|---|---|
| `index.db` | Search data, links, and the page properties for database queries | You lose nothing. Mind builds it again. |
| `state.db` | The agent changes, the approval of agent writes, and the sync state. The tables are in `contract/state_database.rs`. | You lose the change marks and the undo of agent changes. At the next sync conflict, Mind keeps the two files. |

`state.db` keeps these texts:

| Text | Where | Use |
|---|---|---|
| Merge base of a local write | None. The writer gives `text_before` to the write path (section 3). | Merge of two local writers |
| Merge base of sync | `synced_files.synced_text`. It is `NULL` for a file that is not a page. | Merge of a local change and a remote change (section 4) |
| Undo of the keys that the user types | Memory of the app. It is not in `state.db`. | Undo and redo in the editor |
| Text before and after an agent write | `agent_changes.text_before` and `agent_changes.text_after`. `text_before` is `NULL` when the agent made the page. | The marks on changed blocks (A6), and the undo of an agent change after a restart |

Reason: block keys are only in memory, thus a merge base by block cannot stay in `state.db`. The two texts of an agent change give the A6 marks and the undo of that change, also after a restart.

On the Mac, the agent permissions (A4) are also in this folder. `mind mcp` writes only in the vault, thus an agent cannot change them.

## 3. Write path

![Write path](diagrams/3-write.svg)

The app, `mind mcp`, the `mind` CLI, and sync use this one path. The trait is `VaultWriter` in `contract/vault_writes.rs`.

| Step | Page file (`write_page_text`) | File that is not a page (`write_vault_file`) |
|---|---|---|
| 1 | The writer gives `text_before`, the text that it read, and `text_after`. `text_before` is `None` for a new page. | The writer gives `content_before` and `content_after`. |
| 2 | The write path starts a write transaction of `state.db`. | Same |
| 3 | In the transaction, it compares the file bytes with `text_before`. | In the transaction, it compares the file bytes with `content_before`. |
| 4 | Equal: it writes `text_after`. The result is `Written`. | Equal: it writes `content_after`. |
| 5 | Not equal: it merges. `text_before` is the base. The file and `text_after` are the two sides. The file gets the merged text. The result is `Merged`. | Not equal: it does not merge. The error is `ChangedByOtherWriter`. The caller reads the file and makes its change again. |
| 6 | The merge fails: the file on disk does not change. The write path writes the text of the writer to a second file in the folder of the page. The result is `ConflictCopyWritten`. | — |
| 7 | It writes a temporary file and gives it the name of the file. | Same |
| 8 | For an agent, it adds one row to `agent_changes`. Then it commits the transaction. | It commits the transaction. |

- The SQLite transaction is the lock. There is no socket and no lock file, thus no lock stays after a crash.
- An external editor does not use this path. The byte comparison finds its changes, and the merge keeps them.
- The write path does not examine the agent permissions (A4). The caller does that before the call.
- Reason: with a merge base in `state.db`, the app can save after an agent and remove the agent change. The `text_before` of each writer prevents this. A byte comparison needs no hash library.

## 4. Sync

![Sync](diagrams/4-sync.svg)

- **Timing.** Mind saves to disk in 1 s or less. It uploads after 3 s with no input. It uploads immediately when the app moves to the background or when you open a different page.
- **Encryption.** `age` encrypts each file, each log entry, and each snapshot on the device, before the first upload. Object names are random, thus the bucket shows no file names.
- **Snapshots.** After each 1,000 log entries, a device writes a snapshot of the vault state. A new device starts from the last snapshot.
- **Deletion and rename.** Each deletion and each rename is one log entry. A deleted object stays in the bucket for 30 days.
- **Setup code.** One text string contains the key and the bucket credentials. Copy it on the Mac and paste it on the iPhone. Keep a copy in your password manager. Without the code, nobody can read the bucket.

## 5. Speed rules

![One key, one frame](diagrams/5-frame.svg)

1. Lay out and draw only the blocks on the screen. Do not lay out a full long list or a full table.
2. One key changes one block. Keep the shaped text of all other blocks.
3. Do no file, parse, index, highlight, or sync work on the UI thread.
4. The model work for one key takes less than 0.1 ms.
5. On the Mac, use the retained rendering of gpui-fast.

Pass rule: on a page of 10,000 mixed blocks, 95% of frames take less than 8.3 ms while you type, scroll, and drag a block. A key event gives a submitted frame in less than 8 ms.

## 6. Milestones

![Milestones](diagrams/6-milestones.svg)

At the end of each milestone, its features work on real data.

Do these tests in M0, before feature work:

| Test | Pass | If it fails |
|---|---|---|
| Editor speed, on the first part of the real Mac editor | The editor obeys the pass rule of section 5. The clipboard and IME work. | Remove the `gpui-fast` feature and do the test again. |
| Model speed | One key takes less than 0.1 ms. | Make the operation smaller. |
| Round trip, with a fuzzer | Mind opens and saves each file and changes no byte. `comrak` reads `> [!toggle]-`. | Read the callout line with our own code. Change the YAML lines with our own code. |
| Full-text search | A search of 50,000 pages takes less than 50 ms. | Change to `tantivy`. |
| Quick find | A search of 50,000 titles takes less than 50 ms. For 20 real searches, the results are not worse than those of `nucleo-matcher`. | Change to `nucleo-matcher`. |

Before the iPhone editor work starts, do a test of autocorrect, swipe typing, and dictation, and measure the BoltFFI bridge.

## 7. Risks

| Risk | Control |
|---|---|
| The editor is the largest task. GPUI has no rich-text editor, thus we build the text layout, the selection, and the IME input. | Do the editor speed test in M0. Use the code of Quiet and `gpui-editor-ui`. |
| Slow frames. Quiet has a median frame of 5.1 ms while you type. But 95% of its frames are not yet in the 120 Hz limit. | Obey the rules of section 5 from the first line of code. |
| Data loss in the round trip and in the merge. The app, agents, external editors, and sync all write files. | Do the fuzz test in M0. Use one write path. Keep the Git history. |
| New dependencies: gpui-fast 0.1.x, BoltFFI 0.32, `yaml-edit` 0.3, `frizbee`. | Commit `Cargo.lock` and update one dependency at a time (section 8). Put each one behind a small interface. The alternatives are `gpui-pre`, UniFFI, a standard YAML parser, and `nucleo-matcher`. Patches for the clipboard and IME will be necessary: Quiet has approximately 70 patches. |
| Two editors. On the iPhone, autocorrect, swipe typing, and dictation use text composition. | Do a test of them before the iPhone editor work starts. Keep the bridge calls few: operations go in, and changed blocks come out. Do not make one call for each character. |
| After a crash, an incomplete upload, or a long time offline, sync must give the same vault on the two devices. | Do tests of deletion, rename, and conflict with two clients and an S3 stub that fails on command. |
| Prompt injection. Page text can contain instructions for an agent. | Mark tool results as untrusted data. Keep the approval prompts on by default. |

## 8. Code rules

These rules come from the official Rust documents. The last column gives the source. We read the sources on 2026-12-06, with Rust 1.100.1.

A change is complete only when these three commands pass:

```
cargo fmt --check
CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets
cargo test --workspace
```

| Topic | Rule | Source |
|---|---|---|
| Workspace | Use one virtual workspace with `members = ["crates/*"]` and `resolver = "3"`. | Cargo Book: Workspaces |
| Shared settings | Put `edition = "2024"` and `rust-version` in `[workspace.package]`. Put each dependency in `[workspace.dependencies]`. Put the lints in `[workspace.lints]`. Add `[lints] workspace = true` to each crate, because Cargo does not inherit lints automatically. | Cargo Book: Workspaces, Lints |
| Toolchain | Use the latest stable Rust. Put its version in `rust-toolchain.toml`, thus each thread uses the same compiler. Do not use nightly features. | Cargo Book: Rust version |
| Versions | Write each dependency version with three parts, for example `"1.3.0"`. Do not use `=` or `*`. Commit `Cargo.lock`. Update one dependency at a time. Add a dependency only when the code uses it, because Cargo warns about each dependency with no use. | Cargo Book: Resolver, FAQ |
| Release profile | Set `lto = "thin"` and `codegen-units = 1`. Measure before you change other settings. Put profiles only in the root `Cargo.toml`. | Cargo Book: Profiles |
| Crate layout | Put the logic in `src/lib.rs`. `src/main.rs` only starts the program and reports an error. | Rust Book 12.3 |
| Module files | Use `foo.rs` and `foo/bar.rs`. Do not use `foo/mod.rs` or `#[path]`. | Rust Book 7.5, Style Guide |
| Files | Make a file only when it has code. Do not make a file with only a comment, an empty function, or a list of re-exports. | Project rule |
| One purpose | A module has one purpose, and its first doc line names it. A function does one thing. When a file has two purposes, divide it. | Rust Book 7, 12.3 |
| Closed and open sets | Use an enum when the crate knows each case, and `match` on it. Use a trait when other code adds cases. | Rust Book 6, 18.2 |
| Small traits | A trait has a small number of methods that belong together. A function asks for the smallest trait or type that it uses. The doc comment of a trait gives the behaviour that each implementation must keep. | API Guidelines: Flexibility |
| Outside world | Core logic gets the file system, the clock, the network, and the database as an argument: a small trait or a plain value. Thus a test can give a different one. | Rust Book 12.3, API Guidelines: Flexibility |
| Readability | Write the code for the person who reads it. Use full words in names. Return early with `?`, and keep the nesting shallow. Use a plain function before a macro or a generic parameter. Do not make code shorter or faster at the cost of readability unless a measured value makes it necessary. | Project rule, Style Guide |
| Unit tests | Put them in the file of the code, in `#[cfg(test)] mod tests`. | Rust Book 11.3 |
| Integration tests | Put them in `tests/` of the crate. Put shared helpers in `tests/common/mod.rs`. | Rust Book 11.3 |
| Speed tests | Put them in `benches/` of the crate. Use Criterion with `harness = false`, because `#[bench]` is not in stable Rust. | Cargo Book: `cargo bench` |
| File names | Use `snake_case` for modules. Use `kebab-case` for files in `tests/`, `benches/`, and `src/bin/`. | Cargo Book: Package layout |
| Format | Use `rustfmt` with its default settings. Do not add a `rustfmt.toml`. | Style Guide |
| Lints | Use the default Clippy groups and remove all warnings. Do not set the `restriction` group or the `nursery` group to on. Add a `pedantic` lint only by its name. Keep each default lint of rustc, Clippy, and Cargo on. Do not set a lint to `allow`, in `Cargo.toml` or in the code. Correct the cause of each warning. If a lint is wrong for one item, stop and report. | Clippy book, rustc book: Lint levels |
| Names | Use `UpperCamelCase` for types, traits, and enum variants. Write an acronym as one word: `McpServer`, `Uuid`. Use `snake_case` for functions, methods, modules, and variables. Use `SCREAMING_SNAKE_CASE` for constants and statics. | API Guidelines: Naming |
| Method names | Name constructors `new`, `with_…`, or `from_…`. Name conversions `as_` (no cost), `to_` (a cost), or `into_` (it takes the value). Do not use a `get_` prefix. Name iterators `iter`, `iter_mut`, and `into_iter`. Keep one word order in all names. | API Guidelines: Naming |
| Clear names | A name tells what the item is or does, without its comment. A function that does work starts with a verb and names its object: `write_vault`, `parse_page`. A function that makes a random value starts with `random_`. Only a getter is a noun. Give the full thing in the name: `BlockKind`, not `Kind`, and `schema_yaml`, not `schema`. Do not use an abbreviation that the documents do not use. Do not use a word with no meaning of its own: `data`, `info`, `item`, `parts`, `Manager`, `Helper`. Use one word for one thing in all files. | Project rule, API Guidelines: Naming |
| Comments | Write each comment and each doc comment in Simplified Technical English (ASD-STE100). One sentence gives one fact or one instruction. Use the active voice and the simple present tense. Use a maximum of 25 words for a description and 20 words for an instruction. Write the articles. Use the same word for the same thing each time. A comment tells why, or what the caller must know. It does not say the name again. | ASD-STE100, rustdoc book |
| Types | Implement `Debug` for each public type. Implement `Clone`, `PartialEq`, `Eq`, `Hash`, and `Default` where they apply. For an argument with a meaning, use an enum or a new type, not a `bool`. Make struct fields private. | API Guidelines: Interoperability, Type safety, Future proofing |
| Conversions | Implement `From` and `TryFrom`. Do not implement `Into`. | API Guidelines: Interoperability |
| Errors | Return `Result` from a function that can fail. Implement `std::error::Error`, `Send`, and `Sync` for each error type. Write its message in lower case, with no full stop at the end. Give the cause through `source()` or in the message. Do not give it two times. | Rust Book 9, `std::error::Error`, API Guidelines |
| Panics | In product code, use `expect("reason")`, not `unwrap`, and only where a failure is a bug. You can use `unwrap` in tests. | Rust Book 9.3 |
| Imports | For a function, import its parent module. For a type, import the full path. Use a glob import only in tests. | Rust Book 7.4 |
| Documentation | Write a `///` comment for each public item: one summary line, then the details. Add `# Errors`, `# Panics`, and `# Safety` where they apply. Use `//!` only for a crate or a module. Set the `missing_docs` lint to on. Make an item `pub(crate)` if no other crate uses it. | rustdoc book, API Guidelines: Documentation |
| `unsafe` | Use none in `mind-core`: set `#![forbid(unsafe_code)]`. In the other crates, keep each `unsafe` block small. Add a `// SAFETY:` comment and put a safe API around the block. | Rust Book 20.1 |
| `Drop` | A destructor must not fail and must not block. Give a `close` method that returns `Result`. | API Guidelines: Dependability |

The API Guidelines are for published libraries, and we do not publish the Mind crates. Thus these items do not apply: an example for each item, crates.io metadata, release notes, and Serde on each type.

**Libraries.** Before you use a library, read its documentation for the version in `Cargo.lock` (`docs.rs/<crate>/<version>`). Read the examples in its repository. Use the pattern that the documentation gives. Do not write its API from memory. Give the page name in your report.

**Swift.** The iPhone code obeys the Swift API Design Guidelines of swift.org.
