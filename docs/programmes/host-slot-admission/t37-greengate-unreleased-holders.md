+++
type = "research"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# greengate holders with no release row in `waits.jsonl`

## Question

While counting for [t35](t35-relais-killed-waiter-end-row.md), the journal
from 2026-11-27 11:22 to 11-29 01:37 showed 252 `admitted` and 42 `handed`
rows for greengate, but only 245 `released`. Are the missing releases
holders that were killed, holders still running when the window ended, or
rows the crate fails to write? A killed holder that leaves no row hides lost
slot time from every count in this programme.

## Look at

- `/tmp/greenharness-slots-501/waits.jsonl`: match each greengate `admitted`
  or `handed` row to a `released` row by id and pid.
- amont `crates/greenharness-slots/src/lib.rs`: where `released` is written,
  and whether a holder's drop, a panic or a signal skips it.
- `ps` history is gone, so check whether each unmatched pid's admission is
  within a gate run's length of the window's end.

## Answer looks like

- How many holders have no `released` row, split into: still running at the
  window's end, killed (and by what, when that can be told), and a crate path
  that skips the row.
- A decision: no change, or a crate ticket for the path that skips the row.

## Resolution

**Decided: no change.** The 8 missing rows are killed holders, and the
crate has no path that skips a row in a process that unwinds.

How the rows pair. `released` is one row per lease, not per gate: a lease
handed across gates writes `admitted` for each gate and one `released` at
the end (`Release::record`, `greenharness-slots/src/lib.rs:606`). The
ticket's 252 `admitted` against 245 `released` therefore compares gates with
leases, and the 42 `handed` rows are not holders. The pairing that holds is
by pid: a greengate `admitted` row has a release when a `released` row of
the same pid is at or after it.

Counts (`waits.jsonl`, 2026-11-27 11:22 to 11-29 03:02 CET, 1209 rows):

- greengate wrote 267 `admitted` rows. 8 have no later `released` row for
  their pid (3%): pids 16075, 76134, 26324, 26678, 39929, 28742, 37148 and
  56108. Each wrote one row, no second gate, nothing else.
- **Still running at the window's end: 0.** The newest of the 8 was admitted
  about 8 h before the journal's last row, and none of the 8 pids is alive
  now. One lease, `90576-0` (this drive's own pre-commit `cargo-test`), is
  live in `holders/` and is held, not lost.
- **Killed: 8.** A holder that exits without unwinding writes no
  `released` row (the `Drop` note at `lib.rs:589`), and amont installs no
  SIGINT/SIGTERM handler on the gate path (`capture.rs`'s `holds-until`).
  The journal cannot say which signal or who sent it, and `ps` history is
  gone, so the cause of each kill is not known.
- **A crate path that skips the row: none found.** `process::exit` in
  `greengate/src/main.rs` runs after `run_sub` and `run_hook` return, so the
  lease is already dropped.

Cost of a killed holder: none to the line. The kernel frees its flocks and
the next poller deletes its `holders/` record, so no slot time is held. The
loss is in the journal only: `held_ms` for that lease is never written, so a
count of held time undercounts by about 3% of leases. Counts of admissions
and waits are unaffected.

Why no crate ticket: a handler that writes the row on SIGTERM would compete
with `staged_only`'s handler (the reason `capture.rs` gives), and SIGKILL
would still leave no row. 3% of leases with an unmeasured held time does not
move any count in this programme. Revisit when a count needs `held_ms` per
lease, or when amont has one signal path.

How to recount: `jq -s` over `waits.jsonl`, greengate `admitted` rows with
no `released` row of the same pid at or after their `at_ms`.
