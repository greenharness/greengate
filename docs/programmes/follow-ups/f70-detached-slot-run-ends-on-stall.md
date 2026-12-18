+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
+++
# A detached `slot run` worker ends on a stalled line, not at 1800 s

## Question

host-slot-admission t41 (2026-12-18) found one detached `slot run` worker that
ended `exited 75` at its fixed 1800 s ceiling at `1 ahead`, while 6 hook waits
were admitted during its wait: a moving line. Admitted waits reached 2043 s on
2026-12-17 (4 of 263 over 1800 s). A detached worker has no caller to outlive,
so t02's rule fits it: end after 300 s with no admission and no position
change, and raise its ceiling to a safety bound of 3600 s. Foreground `slot
run` keeps waiting to its `--max-wait` (t21).

## Look at

- The detached worker in `crates/greengate/src/` (`slot run --detach`, t39)
  and the crate's stall rule (t02, t11).
- host-slot-admission t41's Resolution and t21 (why foreground has no stall
  window).

## Answer looks like

A merged greengate PR: a detached worker ends on a stalled line or at 3600 s,
with a test for each end and for a moving line past 1800 s; it ships in the
next release.
