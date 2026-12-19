+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: a detached `slot run` worker ends on a stalled line (the crate's 300 s rule, `GREENHARNESS_SLOT_STALL_S` its seam) or at a 3600 s safety bound, was a fixed 1800 s; foreground `slot run` keeps no stall window. ADR-0022 and ADR-0028 amended 2026-12-19. Ships in the release after 6.19.0.

- Code: `wait_bounds` in `crates/greengate-runtime/src/slot_cmd.rs` gives a worker (`GREENGATE_SLOT_DETACHED`) `window: Some(300 s)`; `DETACHED_MAX_WAIT` is 3600 s; a ceiling at that default reads `no host slot within --wait 3600s (detached default)`. Both ends exit 75 with the foreground `rerun:` line.
- Tests: unit tests for a stalled line (ends at 300 s), a moving line (still waiting past 1800 s, ends at 3600 s), a short `--wait 200`, a bad seam value and a foreground run; integration test `slot_run::a_detached_worker_ends_on_a_stalled_line`, which fails when `run` is reverted to `window: None`.
- Follow-up: count the detached rows by `end` (`"stalled"` and `"ceiling"`) in `waits.jsonl` a week after the release, and how often a stalled worker was rerun by the same session (the t21 pattern).
