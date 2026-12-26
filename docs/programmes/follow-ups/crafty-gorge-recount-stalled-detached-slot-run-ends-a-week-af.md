+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["slow-wool-raise-the-detached-slot-run-stall-window-from-30"]
repos = ["greengate"]
+++
# Recount stalled detached slot-run ends a week after the 900 s window

## Question

A week after the release carrying the 900 s detached stall window (slow-wool), recount from `waits.jsonl` the detached `slot run` waits that ended `stalled` and the stalled waits followed by a same-session `slot run` within 30 min, with the jq of f73's Resolution. Before-count (2026-12-26): 85 stalled, 71 followed by a rerun. Take it together with dandy-creek (the second host slot floor measurement), since that change may lower the count by itself. Keep the window if reruns fall; otherwise file a ticket naming the next window.

## Look at

- `f73-count-detached-slot-ends-after-6-22.md` (Resolution)
- `dandy-creek-measure-the-second-host-slot-floor-a-week-after.md`

## Answer looks like

Counts before and after, the rerun count, and a verdict: keep, or a fix ticket.
