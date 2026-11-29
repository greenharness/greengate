+++
type = "research"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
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
