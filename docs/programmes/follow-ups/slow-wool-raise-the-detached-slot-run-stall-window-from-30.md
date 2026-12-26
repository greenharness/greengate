+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Raise the detached slot run stall window from 300 s to 900 s

## Question

Change the detached `slot run` worker's stall window from 300 s to 900 s, in `wait_bounds` in `crates/greengate-runtime/src/slot_cmd.rs`. The 3600 s bound stays. Update the tests and `docs/host-slots.md`, and amend ADR-0022 and ADR-0028. Evidence: f73's Resolution (85 detached waits ended `stalled` in 6.22.0's first week, 71 followed by a same-session rerun, 30 would still stall at 900 s).

## Look at

- `f73-count-detached-slot-ends-after-6-22.md` (Resolution)
- `f70-detached-slot-run-ends-on-stall.md`

## Answer looks like

A merged PR with the 900 s window, its tests and docs, and the amended ADRs.
