+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The queued heartbeat lacks a live pilot and three tests

## Question

t20 (#547) shipped without three checks: a live pilot that pastes a real queued
hook's line into the plan's Outcome, tests for the arms of
`WayOut::for_snapshot`, and a rehearsal-level test of the heartbeat's stderr
line. Does the heartbeat behave as the plan says on a real queued hook, and
are its arms covered?

## Look at

- The t20 plan's Outcome section, and its pilot line.
- `WayOut::for_snapshot` and its arms, and the tests that already cover them.
- The stderr output of a queued rehearsal run.

## Answer looks like

The plan's Outcome holds a real queued hook's heartbeat line, every arm of
`WayOut::for_snapshot` has a test, and a rehearsal-level test asserts the
stderr line, all in one merged pull request.

## Resolution

gist: the heartbeat behaves as t20 planned on a real queued hook (its line is in t20's Outcome); a unit test covers both arms of `WayOut::for_snapshot`; two `busy_defers` tests read the queued beat off a real hook's stderr, way out offered and withheld.

Yes. A real queued `clippy` hook (greenbelay worktree, 2026-12-01) printed
the first beat as planned: the ceiling, the kill rule, then `; skip the
queue: rerun with GREENGATE_ON_BUSY=now` last. The line is pasted byte for
byte into the Outcome of `docs/plans/2026-11-27-queued-heartbeat-names-ceiling.md`.

- Arms: `live::tests::the_way_out_is_withheld_in_a_snapshot_and_offered_elsewhere`
  fails when the two arms are swapped.
- Stderr: `busy_defers::a_queued_hook_check_beats_with_the_way_out` and
  `busy_defers::a_queued_rehearsal_check_beats_without_the_way_out` hold one
  slot, read the hook's stderr until the queued beat arrives, then free the
  slot and check that the gate ran and did not defer. With the cadence seam
  reverted, both fail with `no queued heartbeat`.
- Seam: in a `test-hooks` build the heartbeat's beat now goes through
  `clock::scaled`, so the first beat comes at 15 s at the tests' scale of
  0.25. A shipped build is unchanged and still beats at 60 s.

Plan: `docs/plans/2026-12-04-heartbeat-pilot-and-tests.md`.
