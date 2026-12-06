# Mind

Mind is one app that replaces Notion and Obsidian for one person, on the Mac and the iPhone. Its editor and databases behave as Notion's do. It stores pages as Markdown files that the user owns, and coding agents read and write the vault through MCP.

## Stack

- All logic is in the Rust crate `mind-core`. Each app has only its editor view, its input handling, and its layout.
- Mac: gpui-kit 0.12 with the `gpui-fast` feature. Do not add `gpui` from crates.io or from Zed.
- iPhone: Swift, iOS 27 minimum. UIKit for the editor, SwiftUI for the other screens. The bridge is BoltFFI.
- The vault folder is the only source of truth. Each write to it uses the one write path.
- Notion behaviour wins. Markdown is the storage only.
- Do no file, parse, index, highlight, or sync work on the UI thread.
- No server, no telemetry, and no network call unless sync is on.
- Use the libraries that the tech plan names. Do not add a library and do not replace one without approval.

## Code rules

These are the rules in short form. The full rules, with their sources in the official Rust documents, are in `docs/04-tech-plan.md` section 8. Read that section before you write code.

- Readability comes first. Do not make code shorter or faster at the cost of readability unless a measured value makes it necessary.
- The structure follows the SOLID principles, in these forms:
  - A file has one purpose, and its first doc line names it. A function does one thing. When a file has two purposes, divide it.
  - Use an enum for a closed set of cases. Use a trait for a set that other code extends.
  - Keep each trait small. A function asks for the smallest trait or type that it uses.
  - The doc comment of a trait gives the behaviour that each implementation must keep.
  - Core logic gets the file system, the clock, the network, and the database as an argument. Thus a test can give a different one.
- Make a file only when it has code. Do not add a placeholder file, an empty module, a stub function, or a file of re-exports.
- A name tells what the item is or does, without its comment. A function that does work starts with a verb and names its object. Do not use an abbreviation, or a word with no meaning of its own.
- Write each comment and each doc comment in Simplified Technical English (ASD-STE100). A comment tells why, or what the caller must know. It does not say the name again.
- Do not turn off a lint: write no `allow` and no `expect` attribute, in `Cargo.toml` or in the code. Correct the cause of the warning.
- Add a dependency only when your code uses it. Copy its line from `docs/04-tech-plan.md` section 1, "Dependency lines".
- Read the documentation of a library before you use it.

## Delivery

- Deliver each change as a pull request to `main`, and merge it when its checks pass.
- When you start a thread or a subagent, tell it in its prompt to read this file first.

## Rules of the owner

Read this file before you start a task. These rules come from the owner.

| Topic | Rule |
|---|---|
| Decisions | When you think that a decision needs the owner's review, decide it yourself. Put performance and user experience first, with almost equal weight (49 to 51). Put code readability after them. Record each decision and its reason for the owner's review. |
| Libraries | Do not write your own code for work that a well-maintained crate or tool does. Before you add a dependency, read its documentation and use its newest version. A library that the tech plan does not name still needs the approval of the owner. |
| Structure | Obey the SOLID principles and the official Rust practices. Do not make shim files. |
| Models | Give each task thread the model of `docs/05-build-plan.md` section 2. Use only Claude models for threads and subagents. Do not spend Amp credits after the Claude subscription of the owner runs out. |
| Context | Do the work in subagents and task threads. Ask them for short reports with links. |
| Lean threads | When the context of a thread passes about 150k tokens, stop. Write a short handoff note and continue in a fresh thread. The coordinator also tells the Puck thread of the owner the ID of its new thread. |
| Relayed decisions | When a thread or a person relays a decision of the owner, read the words of the owner with `read_thread` before you act on it. |
| Evidence | Each pull request has evidence in its description. For a UI change, give screenshots, or a short recording for a change of behaviour. For other changes, give the evidence that applies: test output, benchmark numbers, CLI output, or files before and after. Always give the results of the three check commands. |
| Review stops | Stop for review only when there is enough to review. |
| Mac checks | Build and test the Mac app on a Linux orb. Use a Mac satellite only for the most critical checks that Linux cannot do, such as text rendering, typing feel, frame timing, and macOS-only features. Do several tasks in one Mac session, use `mac.medium`, and stop the Mac when the checks are done. List each check that you did not do. |

## Commands

Run each command from the repository root. `rust-toolchain.toml` selects the compiler. On a Linux orb, the pre-setup script of the Amp project installs `rustup` and the libraries that `mind-mac` links.

```
cargo build --workspace     # build all crates
cargo run -p mind-mac       # open the Mac app
```

A change is complete only when these three check commands pass:

```
cargo fmt --check
CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets
cargo test --workspace
```

## Screenshots

- A screenshot can be the evidence for a UI result. Take it with `scripts/window-shot.sh <out.png>` while the Mac app is open. It captures only the Mind window.
- Do not capture the full screen or a window of a different app. The screen can show private data.
- Open the app with test data, not with the real notes of the user.
- Look at each picture before you keep it. If it shows something that is not Mind or test data, delete it.

## Documents

Read a document only when the task needs it. Do not copy its content into this file.

| Document | Holds | Read it when |
|---|---|---|
| `docs/01-prd.md` | Features with their IDs, constraints, success criteria. | You need the scope of a feature. |
| `docs/02-site-contract.md` | Screen structure, UI text, and behaviour. | You build or change a screen or an interaction. |
| `docs/03-design-standard.md` | Colours, type, spacing, depth, motion. | You make a visual decision. |
| `docs/04-tech-plan.md` | Stack, file format, write path, sync, speed rules, risks, code rules. | You write code or select a library. |
| `docs/05-build-plan.md` | Tasks, their phases and dependencies, and the rules for threads. | You start or complete a task. |

Write each document in Simplified Technical English (ASD-STE100): short sentences, active voice, simple present tense. Use a table before prose.

On the Mac, after you change a file in `docs/` or this file, run `~/Dev/plans/mind/sync.sh`. It copies the documents to the `plans` repository.
