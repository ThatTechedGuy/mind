# Progress of slices 7 to 12

The run has finished: slices 7 to 11 are on main, and slice 12 is on hold.
To resume: read this file, then `slices-7-12.md`. Do not start finished work again.

| Slice | Status | Branch | PR | Last step done | Next step |
|---|---|---|---|---|---|
| 7 Find and link | Merged | `slice7` | #166 | Merged as `91a5e1b`. Schema version 12. The full suite passes on main: 217 tests | Done |
| 8 Safe and open | Merged | `slice8` | #169 | Merged as `15a79ec`. Schema version 13. The full suite passes on main: 238 tests | Done |
| 9 Databases | Merged | `slice9` | #168 | Merged as `9d9efb8`. Schema version 11. The full suite passes on main: 194 tests | Done |
| 10 AI assistants | Merged | `slice10`, then `slice10-undo` | #170, #172 | Merged as `11543f8`. The fix of Undo and tabs is merged as `6ee9bcc`. Schema version 14. The full suite passes on main: 333 tests | Done |
| 11 Sync | Merged | one for each step | #174 to #185 | Merged as `7eb09ae`. Schema version 18. The full suite passes on main, with the S3 server in Docker: 424 tests | Test a real bucket before the owner syncs real notes |
| 12a iPhone base | **On hold** | `slice12a` | #167, draft | Stopped at `c1738e7`. The CI jobs "iPhone app (blocks)" and "iPhone app (all the others)" failed there. Thread `T-01a2a42b-5de3-7426-8178-0222b114fca1` | Keep the branch. Do not merge, change, or delete it until the owner starts Slice 12 again |
| 12b iPhone features | **On hold** | | | Not started | Do not start |

## Slice 11

On Dec 24 the owner agreed to the plan and said: "go ahead and implement, merge to main". On Dec 26 the
owner said to test with Docker and not with a real bucket: "use docker dude".

- Settings has Amazon S3, Cloudflare R2, and other storages with the S3 requests. No real one was tested.
  The README has the command that runs the tests on a real bucket.
- iCloud waits. It needs the paid membership of Apple, and the owner agreed to wait.
- Speed, release build, two devices through SeaweedFS and Toxiproxy in Docker. "Home" has 60 ms of delay and
  5 MB/s up for each connection, and "bad" has 250 ms and 0.6 MB/s. One change shows on the other device
  after 1.8 s with no delay, 2.1 s at home, and 2.9 s on the bad line (median of 60). The longest took 4.3 s,
  and the limit is 5 s. At home, 50,000 pages take 106 s for the first send, 3.2 s for the full copy, and
  27 s for the join. The first send is long because it sends 1,000 rows at a time, one entry after the other.
- When both devices wrote at the same time, and when the line was cut and came back, both ended with the
  same notes and no work of the user. The limit of Toxiproxy is for each connection, thus many uploads at
  the same time are slower on a real line.

## Hold on Slice 12

On Dec 24 at about 10:00 the owner said: "Do not start slice 12 yet delete all code". Slice 12 is on hold,
with 12a in it. The owner then answered: "Keep the slice 12 code on its branch, on hold". Thus delete
nothing, and do not merge #167, also when its checks are green. Start Slice 12 again only when the owner
says so. Slice 10 goes on, and uses nothing from `slice12a`.

- All the work of 12a is on `slice12a` and in #167. Nothing is uncommitted, and none of it is on main.
  The small `mind-ffi` crate on main is older than Slice 12.
- Two UI tests failed in CI at `c1738e7`: `BlockTests.testWideTable` (the text went into the wrong cell)
  and `NotesTests.testDragBelowTheTree` (the page did not move). Both passed at `bd28d1e`. The cause is
  not known.

## State of the run

- Orchestrator: worktree `mind-overnight`, branch `slices-7-12-docs`. Each slice has its own Amp
  thread and worktree. The orchestrator merges.
- The Mac stayed awake with `caffeinate`. It was stopped at the end of the run.
- Usage resets: the owner allows only the one that expires on Dec 25. When a limit is reached, first
  look at the time of its normal reset. About one hour or less: wait. Much longer: use that one reset,
  but only when its date shows that it is the correct one. Write the choice and the wait here.
  Not used.
- The Mac had no power from about 05:20 to 10:00 on Dec 24, and all work stopped. No work was
  lost. At 18:52 it was on its battery, at 83%.
- Slice 8 speed with a page of 10,000 blocks: the part of a save on the UI thread stays at 0.07 ms. A
  whole save takes 0.18 ms, and its maximum went from 3.89 to 7.63 ms. A restore takes 40 ms.
- Baseline on `939c63f`: all the tests pass, 91 e2e tests in 3.8 s.
- Slice 7 speed with 50,000 pages, median: usual searches took 54 to 148 ms before and take 15 to 44 ms
  now. Ten words take 58 to 89 ms. The first save of a page of 10,000 blocks went from 220 ms to 360 to
  580 ms on the database thread. The migration takes 2.6 to 3.5 s, one time. Not measured after the merge
  with Slice 9.
- Slice 9 speed with 10,000 rows, median: sort by text 5.2 ms, filter with sort and groups 8.0 ms, table
  frame 1.5 ms, board frame 0.7 ms.
- Slice 12a speed in the simulator with 10,000 blocks: a normal scroll takes 4.1 ms for each frame, median.
  A very fast scroll drops about half of the frames. A key takes 6 ms, and Return 50 ms.
- For 12b, from 12a: run `update_links` after a rename, open a page link on a tap, keep a link whole after
  a spelling correction of iOS, and add the app icon.

## Decisions of the orchestrator

- The Trash screen and the 30-day removal go into Slice 8, because no slice had them.
- Slice 12 has a base part that runs early.
- Sync merges rows, with no CRDT. The reason is in the plan.
- Assistants can use the Trash, and their default access is "change freely".
- Slice 10, tables that changed on both sides: review rounds 5 to 7 each found faults there that harm
  notes, most of them from the fix before. Round 8 found more, thus `0ee7d02` made the design smaller. When
  both sides changed the rows or columns, a merge keeps both tables, and Undo refuses and points to the
  page history.
- Slice 10, Undo of page text does not merge. It works only when the blocks that the assistant changed are
  still as it left them, and, for a change of the structure, when the page still has the same blocks in the
  same places. Else it changes nothing and points to the page history. Three reviews each found a new way in
  which the merge in Undo harmed a page.
- Slice 10, live merge: a line in which the user writes does not become a tabs block. A tab goes to the tabs
  block of the side that moved it.
- Slice 10, the last limit: a new tab of the user becomes plain lines in another place when an assistant moves
  the tab before it to other tabs in the same second. No word is lost, and there is no safe small fix. The owner
  decided on Dec 24 to merge #172 with this limit. A real fix merges the parent of each block.
- Slice 10, the lost word: with two apps open on one file, one word was lost in a random test. `6e90999`
  fixes the cause in the merge. The last review repeated the
  sequence and 4,000 others with two apps, and no word was lost.
- Slice 10, known limits for the morning report: only the last change of an assistant gets the bar with
  Undo, and a change made while Mind is closed gets none. The stored lists of blocks make the file grow.
