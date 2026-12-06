# Mind — Build Plan

Version 1.0 · 2026-12-06

This plan tells how to build Mind with Amp. It divides the work of `04-tech-plan.md` into tasks that different threads do at the same time. The feature IDs (S1, E4) are from `01-prd.md`.

## 1. Method

![Phases](diagrams/build-phases.svg)

- One task is one Amp thread. Each thread has its own working copy: an orb thread, or a `git worktree` on the Mac.
- Start a task when each task in its **Depends on** column is on `main`. Start all such tasks at the same time.
- The milestones of the tech plan are the gates. Core work for a later milestone starts when its inputs are ready.
- Do the tasks with `mac/` or `ios/` files on the Mac, because macOS must build them.
- A UI task has files in `mac/` or `ios/`. Task 1.12 is not a UI task.
- ⚠ shows a high-risk task. It can lose your notes or show them to other persons.

| # | Rule |
|---|---|
| 1 | A task changes only the files in its **Files** column. |
| 2 | Phase 0 makes the contract: the types and the function signatures of each module. Thus a thread can build its module before the other modules are complete. Do not change the contract in a task. If the contract is wrong, stop and report. |
| 3 | Only the merge thread changes the contract and `AGENTS.md`. In the other shared files (`Cargo.toml`, `Cargo.lock`, `lib.rs`, `main.rs`, and each module declaration file), a task adds only the lines for its own modules and dependencies (rules 7 and 8). |
| 4 | A task is complete when its acceptance criteria pass and the three check commands of tech plan section 8 pass. A UI task must also agree with the site contract and the design standard. A UI task or a ⚠ task must also have its evidence file (section 3). |
| 5 | Put up one pull request for each complete task and merge it to `main` immediately. |
| 6 | Before the merge of a ⚠ task, a second thread reads the diff and looks for data loss. It writes its findings in the evidence file. |
| 7 | A task adds a dependency only when its code uses it. Use the line of tech plan section 1, "Dependency lines". Put it in `[workspace.dependencies]` and in the `Cargo.toml` of the crate that uses it. If two branches change `Cargo.lock`, the merge thread keeps the two sets of lines and runs `cargo check --workspace`. |
| 8 | A task makes a file only when the file has code. Do not make a placeholder file, an empty module, or a stub function. The task adds the `mod` line of each file that it makes. A task makes a crate when it makes the first file of that crate. |

When tasks are complete, start one merge thread. It merges each branch to `main`, runs all tests, and corrects conflicts. For each task, it adds one row to `docs/evidence/README.md`: the ID, PASS or FAIL, each measured value with its limit, and the date. Use a new thread for each group of merges.

## 2. Models

In Amp, a subagent uses the model of its thread. Thus you set the model for each thread.

| Name in the tables | Setting | Use |
|---|---|---|
| Fable | Claude Fable 5.2, effort `high` | Difficult tasks: the contract, the editor, data safety, sync, and iPhone text input. Also the merge thread and the ⚠ reviews. |
| Opus | Claude Opus 5.5, with the effort that Amp recommends | Simple tasks: a library does the work and the test is clear. |

- If the **Model** column gives subagents, tell the thread to use them. They work on different files in one working copy.

## 3. Thread prompt and evidence

`AGENTS.md` has the rules of the project and the build and test commands. Each prompt for a thread or for a subagent tells it to read `AGENTS.md` first.

Start each task with this prompt:

```
Do task <ID> of docs/05-build-plan.md.
First read AGENTS.md, section 1 of that plan, docs/04-tech-plan.md, and crates/mind-core/src/contract.rs.
For a UI task, also read docs/02-site-contract.md and docs/03-design-standard.md. Compare your result with them.
Obey the code rules of docs/04-tech-plan.md section 8.
Change only the files of the task.
The task is complete when its acceptance criteria pass and the three check commands of section 8 pass.
If the contract or a shared file must change, stop and report the change.
Report the test results, each shortcut, and each item that you did not test.
If section 3 of the plan asks for an evidence file, write docs/evidence/<ID>.md.
```

From a terminal, in the worktree of the task: `amp --model <model> --effort high -x "<prompt>"`.

For most tasks, the tests are the evidence. An evidence file is necessary only where a test cannot show the result.

| Task | Evidence | Location |
|---|---|---|
| All | The tests pass on `main`. The merge thread records the measured values. | One row in `docs/evidence/README.md` |
| UI | One screenshot of each state, in light mode and in dark mode. A recording of 30 s or less for movement (a drag, a menu). A "Try it" list: a maximum of three steps that you can do in one minute, with the result that you must see. | `docs/evidence/<ID>.md` |
| ⚠ | The findings of the review thread. | `docs/evidence/<ID>.md` |

For screenshots, use `screencapture` on the Mac and `xcrun simctl io booted screenshot` in the iPhone Simulator.

## 4. Tasks

Paths: `core/`, `mac/`, `cli/`, and `testkit/` are the `src/` folders of `crates/mind-core/`, `crates/mind-mac/`, `crates/mind-cli/`, and `crates/mind-testkit/`. `ffi/` is `crates/mind-ffi/`.

- The declaration file of a folder `foo/` is `foo.rs`, not `foo/mod.rs`. The task that makes the first file of a folder also makes its declaration file.
- The files of a task include its files in `tests/` and `benches/` of its crate. Give each file the name of its module: `tests/markdown.rs`, `benches/ops.rs`.

### Phase 0 — Foundation

Do 0.1 first. Then do 0.2 and 0.3 at the same time.

| ID | Description | Files | Depends on | Acceptance criteria | Model |
|---|---|---|---|---|---|
| 0.1 | **Workspace.** Run `git init`. Make a virtual Cargo workspace with the settings of tech plan section 8. Add only the dependencies that the code uses. Make an empty Mac window. Write the build and test commands in `AGENTS.md`. | All files | — | The three check commands of tech plan section 8 pass. The window opens. | Fable |
| 0.2 | **Contract.** Write the block types, the inline types, and the operation types. Write the function signatures of each core module. Write the tables of `state.db` and `index.db`. | `core/contract.rs` | 0.1 | It compiles. You approve it. | Fable |
| 0.3 | **Test data.** Make a generator for a vault of 50,000 pages and for a page of 10,000 mixed blocks. Make one for a database of 10,000 rows and for the fuzzer files. | `testkit/` | 0.1 | The generator makes each data set. | Opus |

### Phase 1 — Core and the first part of the editor (M0)

Start all 12 tasks at the same time.

| ID | Description | Files | Depends on | Acceptance criteria | Model |
|---|---|---|---|---|---|
| 1.1 ⚠ | **Markdown** (S3). Read a page into blocks and write it back. Include the forms of tech plan section 2 and raw blocks. Keep each `^id`. | `core/markdown.rs` | 0.2, 0.3 | The fuzzer finds no file that changes when Mind opens and saves it. A change to one block changes only the bytes of that block. | Fable |
| 1.2 | **Page properties** (S2). Read and change the YAML with `yaml-edit`. | `core/props.rs` | 0.2 | A change to one key keeps all other bytes. | Opus |
| 1.3 | **Operations** (E6). Make the operations, undo, and redo. | `core/ops.rs` | 0.2, 0.3 | One key takes less than 0.1 ms on 10,000 blocks. Undo of each operation gives the page before the operation. | Fable |
| 1.4 | **Vault** (S1, S4). Make the page tree, child folders, `_order.yml`, `_assets/`, and `.mind/`. Make move, rename, and move to the Trash. | `core/vault.rs` | 0.2 | A test for each item passes. | Opus |
| 1.5 ⚠ | **Merge** (Y3). Make the three-way merge: by block, then by word. If the merge fails, keep the two files. | `core/merge.rs` | 0.2 | A table of merge cases passes. No case loses text. | Fable |
| 1.6 ⚠ | **Write path** (A6). Make `state.db`, the write path of tech plan section 3, and the author rows. | `core/state.rs`, `core/write.rs` | 0.2 | Two processes write one page and Mind loses no change. If a write operation stops, the file stays complete. | Fable |
| 1.7 | **Index** (S6). Make `index.db`: full-text search, links, backlinks, page properties, and a full rebuild. | `core/index.rs` | 0.2, 0.3 | A search of 50,000 pages takes less than 50 ms. After you delete the index, Mind builds it again. | Opus |
| 1.8 | **Quick find** (N2). Make the title search with `frizbee` and the rank weights of tech plan section 1. | `core/find.rs` | 0.2, 0.3 | A search of 50,000 titles takes less than 50 ms. For 20 real searches, the results are not worse than those of `nucleo-matcher`. | Opus |
| 1.9 | **File watch and Git** (S5, S9). Make the file watch and the Git auto-commit. | `core/watch.rs`, `core/git.rs` | 0.2 | An external change gives one event. One save operation gives one commit. | Opus |
| 1.10 | **Code colours** (E10). Add `tree-sitter` with the 26 languages. Do the work off the UI thread. | `core/highlight.rs` | 0.2 | Mind gives colours to a sample of each language. | Opus. One subagent for each five languages. |
| 1.11 | **Mac editor, first part.** Make a virtual list of text blocks with the caret, text input, selection, IME, the clipboard, and a frame-time log. | `mac/editor/` | 0.2, 0.3 | The editor obeys the pass rule of tech plan section 5. | Fable |
| 1.12 | **Theme** (P1). Write the colour values and the size values of `03-design-standard.md` for the light, dark, and system themes. | `mac/theme.rs` | 0.1 | Each value of the design standard has a name in the code. | Opus |

### Phase 2 — Mac editor, agent tools, and core for later milestones (M1)

Start 2.1, 2.8, 2.9, and 2.11 to 2.16 at the same time. Start 2.2 to 2.7 and 2.10 when 2.1 is on `main`. Start 2.17 when 2.8 and 2.10 are on `main`.

| ID | Description | Files | Depends on | Acceptance criteria | Model |
|---|---|---|---|---|---|
| 2.1 | **Editor frame** (E7). Make the block view interface and the interfaces for marks, menus, and drag. Make nested blocks, indent, the Enter and Backspace rules, multi-block selection, and the undo keys. | `mac/editor/` | 1.1, 1.3, 1.11 | You can type, nest, select, and undo on 10,000 blocks. The editor obeys the pass rule. | Fable |
| 2.2 | **Block views** (E1, E11). Make Heading 1–4, lists, to-do, toggle, toggle heading, quote, callout, divider, and image. | `mac/blocks/`, one file for each type | 2.1, 1.12 | Mind shows, changes, and saves each type as the correct Markdown. | Fable. One subagent for each block type. |
| 2.3 | **Inline marks and format toolbar** (E5, E8). Make each mark and the toolbar. | `mac/marks.rs`, `mac/toolbar.rs` | 2.1, 1.12 | You can see, set, and remove each mark. Mind saves it. | Fable |
| 2.4 | **`/` menu and Markdown shortcuts** (E2, E3). Make the menu and the shortcuts. | `mac/slash.rs`, `core/shortcuts.rs` | 2.1 | The menu inserts each block type. The shortcut of each block type inserts it. | Opus |
| 2.5 | **Handle** (E4). Make the `⋮⋮` handle, the block menu, and block drag. | `mac/handle.rs`, `mac/drag.rs` | 2.1 | The editor obeys the pass rule while you drag a block. | Fable |
| 2.6 | **Tables** (E9, E19). Make grid input, Tab between cells, auto-align, and column sort. | `mac/blocks/table.rs`, `core/table.rs` | 2.1 | You change a table as a grid. Mind saves it as a Markdown table. | Fable |
| 2.7 | **Code block** (E10). Make the code block with colours. | `mac/blocks/code.rs` | 2.1, 1.10 | The editor obeys the pass rule while you type in a code block. | Opus |
| 2.8 | **App shell** (N1, N3, N4, P1). Make the sidebar tree with drag, favorites, delete to the Trash, the topbar, and back and forward. Make the Settings window with the theme control. | `mac/shell/` | 1.4, 1.9, 1.12 | Each action changes the vault files correctly. | Fable |
| 2.9 | **Quick find window** (N2). Make the window. | `mac/find.rs` | 1.7, 1.8, 1.12 | Results show in less than 50 ms on 50,000 pages. | Opus |
| 2.10 ⚠ | **Links** (L1, L2, L3). Make `[[` autocomplete and the backlinks panel. Make a page rename update its links. | `core/links.rs`, `mac/links.rs` | 2.1, 1.7 | A rename changes each link and no other byte. | Fable |
| 2.11 | **CLI and MCP** (A1, A5). Make the `mind` CLI and `mind mcp` with all A1 tools but "query database". Mark tool results as untrusted data. | `cli/` | 1.4, 1.6, 1.7 | A test calls each tool through MCP. | Opus |
| 2.12 ⚠ | **Permissions** (A4). Make the three modes and the folder allow list. Give no delete tool. | `core/perm.rs` | 1.6 | A write operation outside the allow list fails. A write operation in read-only mode fails. In "ask before write" mode, a write operation fails when the app is closed. | Fable |
| 2.13 | **Database core** (D1, D2, D4). Make `_db.yml`, the property types, filter, sort, group, and query. A query reads `index.db`, not the row files. | `core/db.rs` | 1.2, 1.4, 1.7 | A test for each property type and each filter passes. A filter on 10,000 rows takes less than 50 ms. | Fable |
| 2.14 ⚠ | **Sync store** (Y2). Make `age` encryption, random object names, the `object_store` client, and the setup code. | `core/sync/store.rs` | 0.2 | The test bucket shows no file name and no plain text. A setup code opens the bucket on a second client. | Fable |
| 2.15 ⚠ | **Sync protocol** (Y1, Y3). Make the protocol of tech plan section 4: the log, snapshots, deletion, rename, and merge on conflict. Make an S3 stub that fails on command. | `core/sync/log.rs`, `testkit/s3.rs` | 1.5, 1.6, 2.14 | Two clients have the same vault after a crash, an incomplete upload, and a long time offline. | Fable |
| 2.16 | **Bridge and iPhone keyboard test.** Make a BoltFFI package for Xcode that exports each contract function. Make one screen with one `UITextView` for each block. | `ffi/`, `ios/` | 1.1, 1.3 | The screen runs on your iPhone. The report gives the bridge time for one change. | Fable |
| 2.17 | **Find in page, new window, and shortcut help** (N17, N18, N19). Make find in page with a mark on each match. Make "Open in new window" in the right-click menu of a link. Make the shortcut help. | `mac/find_in_page.rs`, `mac/window.rs`, `mac/help.rs` | 2.8, 2.10 | Find shows each match on a page of 10,000 blocks, and the editor obeys the pass rule. A change in one window shows in a second window of the same page. The help lists each shortcut of the site contract. | Fable |

If autocorrect, swipe typing, or dictation fails on the screen of 2.16, change the iPhone text design before 3.5 starts.

### Phase 3 — Databases, sync, and the iPhone app (M2, M3, M4)

Start each of the seven tasks when each task in its **Depends on** column is on `main`.

| ID | Description | Files | Depends on | Acceptance criteria | Model |
|---|---|---|---|---|---|
| 3.1 | **Agent changes in the Mac app** (A3, A4, A6). Make the permission settings, the approval prompt, the marks on changed blocks, and undo of an agent change. | `mac/agent.rs` | 2.1, 2.11, 2.12 | An MCP write operation shows in the open app with a mark. Undo removes it. | Fable |
| 3.2 | **Database views on the Mac** (D3, D4). Make the table view, the board view, the property editors, and the filter, sort, and group controls. Add "Full-page database" to the `/` menu. | `mac/db/` | 2.1, 2.8, 2.13 | You can see, change, and save a test database in each view. | Fable. One subagent for each view. |
| 3.3 | **Query tool** (A1). Add the "query database" tool to the CLI and to MCP. | `cli/query.rs` | 2.11, 2.13 | A test calls the tool through MCP. | Opus |
| 3.4 | **Sync in the Mac app** (Y1, Y4). Make the copy of the setup code, the upload timing, the status indicator, and the conflict banner. Move synced deletions to the Trash. | `mac/sync.rs` | 2.8, 2.15 | Two Mac vaults stay the same through the test bucket. | Opus |
| 3.5 | **iPhone editor.** Make each editor feature of tasks 2.1 to 2.7 and 2.10 with touch controls. | `ios/Editor/` | 2.16. Tasks 2.2 to 2.7 give the behaviour. | You can change each block type on the iPhone. The iPhone saves the same bytes as the Mac. | Fable. One subagent for each block type. |
| 3.6 | **iPhone screens.** Make these screens in SwiftUI: the page tree, quick find, favorites, backlinks, themes, paste of the setup code, sync status, and image download on open. | `ios/Screens/` | 2.15, 2.16 | A change on the Mac shows on the iPhone 5 s or less after you open the app. | Opus |
| 3.7 | **iPhone database views.** Make the table view and the board view. | `ios/Database/` | 2.13, 2.16 | You can see, change, and save a test database in each view. | Fable |

### Phase 4 — v1

| ID | Description | Files | Depends on | Acceptance criteria | Model |
|---|---|---|---|---|---|
| 4.1 | **v1 tests.** Do criteria 3 to 7 of PRD section 6 on the two devices. Correct each failure. | All files | All tasks | Each criterion passes. | Fable |

## 5. Phase gates and your actions

Amp cannot do these actions. Each action blocks the tasks in the **Blocks** column.

| Your action | Blocks |
|---|---|
| Write 20 real quick-find searches. | 1.8 |
| Give the open values of `03-design-standard.md` section 7. Each row gives its tasks. | 1.12, 2.2 to 2.7, 3.2 |
| Approve `contract.rs`. | Phase 1 |
| **Gate M0.** Do the five tests of tech plan section 6. On a ProMotion display, read the frame meter, and do a test of IME and the clipboard. | Phase 2 |
| Set up Apple signing for your iPhone. Then do a test of autocorrect, swipe typing, and dictation on the screen of 2.16. | 3.5 |
| Make the S3 bucket and its credentials. | 3.4, 3.6 |
| **Gate M1.** Use each Mac feature on a copy of your real notes. | Phase 3 |
| **Gate M2–M4.** Do one task with Claude Code and one task with Amp through MCP. Change one page on the two devices at the same time. | 4.1 |
| **Audit.** Compare the two apps with the PRD, the site contract, and the design standard. Examine structure, consistency, and visual quality. Write each difference in `docs/audit-log.md`. | v1 |
| Use Mind as your only notes app for 30 days (PRD criteria 1 and 2). | v1 |

### Acceptance review

When a phase is complete, do these reviews together, before its gate. For all other tasks, the tests are the review.

| Task | Your review | Limit |
|---|---|---|
| UI | Compare the pictures with the design standard. Do the "Try it" steps. | 3 minutes |
| ⚠ | Read the findings of the review thread. | 2 minutes |

- With these limits, the reviews of one phase take less than 45 minutes.
- If a review fails or takes longer than its limit, start a new thread for that task. Give it the problem as the prompt.
