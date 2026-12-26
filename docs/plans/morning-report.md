# Morning report: slices 7 to 12

Slices 7 to 11 are on main. The four known faults of slice 10 in Undo and in the merge of tabs are
fixed in [#172](https://github.com/ThatTechedGuy/mind/pull/172). You put slice 12 on hold.

| Slice | Status | PR | Tests | Audit and review |
|---|---|---|---|---|
| 7 Find and link | Merged, `91a5e1b` | [#166](https://github.com/ThatTechedGuy/mind/pull/166) | 217 pass on main | Clean |
| 8 Safe and open | Merged, `15a79ec` | [#169](https://github.com/ThatTechedGuy/mind/pull/169) | 238 pass on main | Clean. The last commit, one line for the focus and its test, had no second review |
| 9 Databases | Merged, `9d9efb8` | [#168](https://github.com/ThatTechedGuy/mind/pull/168) | 194 pass on main | Clean |
| 10 AI assistants | Merged, `11543f8` and `6ee9bcc` | [#170](https://github.com/ThatTechedGuy/mind/pull/170), [#172](https://github.com/ThatTechedGuy/mind/pull/172) | 333 pass on main | No open fault in Undo. You decided to merge with one rare limit in the merge of tabs. It is below |
| 11 Sync | Merged, `7eb09ae` | [#174](https://github.com/ThatTechedGuy/mind/pull/174) to [#185](https://github.com/ThatTechedGuy/mind/pull/185) | 424 pass on main | Clean |
| 12a iPhone base | On hold, draft | [#167](https://github.com/ThatTechedGuy/mind/pull/167) | 2 iPhone tests fail in CI | Not finished |
| 12b iPhone features | On hold, not started | none | none | none |

## What needs you

1. **Check the next draft release before you publish it.** The steps that put the new `mind` program into the
   app and sign it run only for a version tag, thus they have not run yet. A merge to main does not change your
   installed app.
2. **Choose the access of AI assistants before you connect one.** The default is "Change freely", so an
   assistant can change each note with no question. Settings → Assistants has "Only read", "Ask before each
   change", and a limit to some pages. The same screen has the commands for Claude Code and Amp.
3. **Test sync with a bucket of your own before you sync your real notes.** All its tests use an S3 server on
   this Mac. No test has run on Amazon S3 or on Cloudflare R2. The README has the command.
4. **Say when the iPhone app (slice 12) can start again.** Its code is on the branch `slice12a`. Two tests
   must be fixed first: typing in a wide table, and dragging a page. The cause is not known.
5. **Give the Apple Team ID** when you want the app on a real iPhone. The steps are in `blockers.md`.

## Decisions made for you

- **A table that you and an assistant change at the same time can show twice.** Mind keeps both when the
  rows or columns differ, so that no text is lost. The first design guessed which rows belong together,
  and it put text in the wrong place in four review rounds.
- **Assistants can use the Trash, but cannot delete for ever.** The PRD said that they cannot delete. The
  newer build sequence said that they can do all that you can.
- **The Trash screen and the removal after 30 days are in slice 8**, because no slice had them. Pages that
  were in the Trash before get 30 days from the upgrade.
- **Changes by one author in 10 minutes are one version** in the page history.
- **Sync merges rows and text, with no CRDT.** You agreed to this on Dec 24.

## Speed

All numbers are medians of release builds on this Mac, if the text does not say more.

| What | Before | After |
|---|---|---|
| Search with 50,000 pages | 54 to 148 ms | 15 to 44 ms |
| Search of ten words, 50,000 pages | not measured | 58 to 89 ms, over the limit of 50 ms |
| Sort by text / filter, sort, and group, 10,000 rows | none | 5.2 / 8.0 ms |
| One frame of a table / a board | none | 1.5 / 0.7 ms |
| Key in a page of 10,000 blocks | 0.79 ms | 0.78 ms |
| Save on the UI thread, 10,000 blocks | 0.06 ms | 0.48 ms |
| First save of a page of 10,000 blocks, database thread | 220 ms | 360 to 580 ms |
| Restore of an old version, 10,000 blocks, database thread | none | 40 ms |
| Undo of a new text in a page of 10,000 lines, the whole command | 40 ms | 34 ms |
| Live merge of a page of 10,000 lines | 4.3 ms | 5.0 ms |
| Change of an assistant until it shows | none | 0.1 to 0.35 s |
| Change on one device until it shows on the other, 60 ms of delay | none | 2.1 s |

- The first start after the update changes the file one time. With 50,000 pages this took 2.6 to 3.5 s.
- The search was measured before the merge with the databases. One search took 219 ms on a busy Mac.

## Known issues

**Limits of slice 10:**

- **A new tab can become plain lines in another place.** You add a tab, and in the same second an assistant moves
  the tab before it to other tabs. No word is lost.
- **A line near a moved tab can leave its tab** when you and an assistant both move blocks in the same second.
  No word is lost.
- **Only the last change of an assistant has the bar with Undo.** A change while Mind is closed has no bar.
  Use the page history, or `mind change list` and `mind change undo ID`.
- **Undo says no** when you changed the same lines after the assistant, or added, removed, or
  moved lines after a change that did the same. It then changes nothing, and the page history can bring back an older
  version.
- **The file grows with the changes of assistants.** 300 new blocks, one by one, in a page of 1,400 blocks
  add about 24 MB.
- **An assistant's edit of a table can remove or move the colours of cells.** Undo gives them back.
- **The last changes can be lost at quit** when another program keeps the file busy for more than 5 s.
- The page history does not have the field values of a database row.
- A page inside a page does not show as a link block in its parent.
- "/" in a code block opens the slash menu. This is older than these slices.
- The PR of each slice has its smaller limits.

**Not checked:** VoiceOver by ear, a real trackpad, an input method, and the frame rate on the screen.

## Screenshots

[Slice 7](../screenshots/slice-7), [slice 8](../screenshots/slice-8), [slice 9](../screenshots/slice-9), and
[slice 10](../screenshots/slice-10). All the notes in them are made up.

## The run

The Mac had no power from about 05:20 to 10:00 on Dec 24, and all work stopped. No work was lost. No usage
reset was used. Slice 10 took the most time: its reviews found new faults in Undo and in merges in almost
each round.
