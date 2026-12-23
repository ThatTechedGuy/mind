# Progress of slices 7 to 12

Only the orchestrator changes this file. It is newest on the branch `slices-7-12-docs`.
To resume: read this file, then `slices-7-12.md`. Do not start finished work again.

| Slice | Status | Branch | PR | Last step done | Next step |
|---|---|---|---|---|---|
| 7 Find and link | Running | `slice7` | #166, draft | Code done. Waits for the screen lock for its pictures, then a last review. Thread `T-01a2a42b-171c-7477-996a-7f4ea335ef20` | Merge when ready, then start 8 |
| 8 Safe and open | Waits for 7 | `slice8` | | | |
| 9 Databases | Running | `slice9` | #168 | Checked at `81add74`: full suite and pictures are good. Held for one round, because some real faults were only listed as known limits. Thread `T-01a2a42b-386a-7492-8812-4ffe1c4a7da0` | Check the new head, then merge |
| 10 AI assistants | Waits for 7, 8, 9 | `slice10` | | | |
| 11 Sync | Waits for 10 | `slice11` | | | |
| 12a iPhone base | Running | `slice12a` | #167, draft | Built, with tests in CI; fixing findings. Thread `T-01a2a42b-5de3-7426-8178-0222b114fca1` | Wait for its reply |
| 12b iPhone features | Waits for 11, 12a | `slice12b` | | | |

## State of the run

- Orchestrator: worktree `mind-overnight`, branch `slices-7-12-docs`. Each slice has its own Amp
  thread and worktree. The orchestrator merges.
- The Mac stays awake with `caffeinate`; its process number is in `.amp/in/caffeinate.pid` of the main
  checkout. Stop it at the end.
- Usage resets: the owner allows only the one that expires on Dec 25. When a limit is reached, first
  look at the time of its normal reset. About one hour or less: wait. Much longer: use that one reset,
  but only when its date shows that it is the correct one. Write the choice and the wait here.
  Not used.
- Baseline on `939c63f`: all the tests pass, 91 e2e tests in 3.8 s.
- Slices 7 and 9 both use schema version 11. The second one to merge moves its script to the end of
  `STEPS`. Both change the quit handler of `services/library/mod.rs`: keep the longer wait of Slice 9.

## Decisions of the orchestrator

- The Trash screen and the 30-day removal go into Slice 8, because no slice had them.
- Slice 12 has a base part that runs early.
- Sync merges rows, with no CRDT. The reason is in the plan.
- Assistants can use the Trash, and their default access is "change freely".
