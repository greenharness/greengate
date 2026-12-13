+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = ["t25-release-after-6-0-0"]
due = "2026-11-29"
repos = ["greengate"]
+++
# Count `slot run` stalls 24 hours after the t21 release install

## Question

24 hours after [t25](t25-release-after-6-0-0.md)'s install, does
`waits.jsonl` show 0 `slot run` rows ending `"end":"stalled"`? And did
same-session retries within 30 minutes fall from t21's 36 of 37?

## Look at

- `/tmp/greenharness-slots-501/waits.jsonl`, wait rows
  (`has("waited_ms")`) with `tool` `greengate slot run`, from the install time
  t25 records.
- [t21](t21-slot-run-waits-past-a-stall.md)'s baseline (37 stalls, 300 to 998 s,
  median 391 s; 36 retried).

## Answer looks like

- Rows by `outcome` and `end` for `slot run`. Pass: 0 `stalled`.
- `timeout`/`ceiling` rows, with `waited_ms` against each row's `--max-wait`
  if the row carries it. Same-session re-queues within 30 minutes after a
  timeout.
- A verdict: held, or what it reopens.

## Resolution

Closed on `docs/hsa-t26`, counted 2026-11-30.

Window: 2026-11-28T20:05 +0100 (t25's install) to 2026-11-29T20:05 +0100,
`at_ms` 1795892700000 to 1795979100000. `waits.jsonl` begins 2026-11-27, so
the whole window is in the file. The installed greengate stayed on 6.1.x for
the window (6.2.0 came 2026-11-30 03:25 CET).

- `slot run` wait rows in the window: 163 `admitted`, 11 `timeout`/`ceiling`,
  **0 `stalled`**. Before the install the file holds 45 `timeout`/`stalled`
  `slot run` rows, the last at 2026-11-28T19:48:45 +0100. No `slot run` row
  ends `stalled` after the install at all. Pass.
- The 11 timeouts: rows do not carry `--max-wait`, but `waited_ms` matches
  it: 9 waited 90 s (the default `--max-wait`), one 600 s, one 900 s (session
  a8b1bbcb's explicit values). Each ended at its caller's deadline. Holders at
  exit: 1 to 3; one at load1 253.
- Same-session re-queues within 30 min of a timeout: 9 of 11 (t21: 36 of 37;
  the same count over this file's pre-install rows: 63 of 66). The count fell
  from 36 to 9 because the stalls are gone; the rate stays high, as a timeout
  at the caller's own deadline invites a retry. 8 of the 9 retries were
  admitted (the other timed out once more, then was admitted 19 s later).
- Two `relais` rows ended `stalled` after the install (pid 83152 at
  20:50 +0100, and pid 4609, t27's probe). relais's own stall is not this
  ticket's; t34 counts relais after v0.98.0.

Verdict: **held.** It reopens nothing new: most remaining timeouts are callers
on the 90 s default `--max-wait`, which the map's "A detached wait for
`greengate slot run`" item already covers.
