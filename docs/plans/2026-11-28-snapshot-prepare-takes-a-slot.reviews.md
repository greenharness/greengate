# Full reviews: a rehearsal's snapshot prepare takes a host slot

## Round 1

- backend, approve-with-changes: high, the prepare must wait as the child pre-push does (`rehearsal.rs:1092`); medium, measure the hold and the gate's re-queue; low, say why `parking()` is false in the worker. All accepted.
- lang:rust, rework: blocking, same busy-policy finding, fix is a `SlotWait::Waits` variant set by `rehearsal_place`; medium, the worker reads `guard.deferred()` so the error names the busy host; low, a `released` row has no name, pick it by pid. All accepted.
- tui, approve-with-changes: high, same busy-policy finding; medium, the step text and a stderr line for the wait. Accepted.
- unix, approve-with-changes: medium, a deferral must read apart from a broken install (accepted); medium, a cancel test for a waiting worker (rejected: a dead waiter's ticket is the slot crate's, covered by `the_queue_lists_who_waits_and_marks_dead_tickets_gone`); low, stdout/stderr split (no edit).

## Round 2

- backend, approve; carried low: Phase 1 names the `wait_plan` arm and its unit-test row; Outcome reads a free-slot gate wait of about 0 as "no contention measured".
- lang:rust, approve-with-changes; carried low: Phase 1 names `SlotWait::Waits` and the `guard.deferred()` read.
- tui, approve-with-changes; carried low: the ceiling error names `greengate.timeout` and the way out; the Code review line says two new messages exist.
- unix, approve; carried low: the ceiling test uses `greengate.timeout 2` (0 reads as 3600).
