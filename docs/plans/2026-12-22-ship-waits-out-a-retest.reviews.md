---
status: done
---
# Reviews: ship waits out a re-test at its first read

## Full reviews (reference)

Round 1: backend, lang:rust, tui, unix, each approve-with-changes. Round 2:
unix approve; backend, lang:rust, tui approve-with-changes. Codex
approve-with-changes.

Carried into implementation:

- The first-read DIRTY exit needs both `conflicting` and `DIRTY`; `DIRTY` alone reads the checks.
- The time left is `--wait` minus elapsed, saturating at 0; the test records the duration given to `clock_deadline`.
- Exit 11 after a failed third read carries `why: cannot re-read the pull request: <error>` and `next: <rerun command>`.
- Tests assert the merge-off note precedes the first retry note, and the failed-read note.
- Opening re-reads and merge rounds are separate budgets: up to 30 s of pauses together; a test covers the combined path, and `docs/ship.md` states it.
- A head change during the first reads asserts the new head is the one checked and merged.

Rejected: measuring a live Forgejo re-test (needs a base moved on the forge).
