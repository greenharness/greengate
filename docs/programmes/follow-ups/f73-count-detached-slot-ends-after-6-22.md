+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
due = "2026-12-26"
+++
# Count detached slot-run ends a week after 6.22.0

## Question

f70 made a detached `slot run` worker end on a stalled line (300 s with no admission and no position change) or at a 3600 s safety bound, where it was a fixed 1800 s. In the week after greengate 6.22.0 (2026-12-19), how many detached rows in `waits.jsonl` ended `"stalled"`, how many `"ceiling"`, and how often did the same session rerun a stalled worker (the t21 pattern)? Keep if few workers end `"ceiling"` and reruns after `"stalled"` are rare; otherwise file a ticket naming the window or the ceiling to change.

## Look at

- `f70-detached-slot-run-ends-on-stall.md`, its Resolution (the `end` values, `GREENHARNESS_SLOT_STALL_S`).
- `~/.local/state/greenharness-slots/waits.jsonl`, rows from 2026-12-19 on.
- host-slot-admission t21 and t41.

## Answer looks like

Counts of detached rows by `end` with the command that produced them, the rerun count, and a verdict: keep, or a fix ticket.
