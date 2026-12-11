+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["t42-release-slot-run-detach"]
due = "2026-12-18"
+++
# Count `slot run` ceilings and detached runs after the detach release

## Question

A week after the greengate release that carries `slot run --detach` (t39:
greengate 6.16.0, installed here 2026-12-11 14:16 +0100, t42),
count one workday (08:00 to 20:00 CET) of `~/.local/state/greenharness-slots/waits.jsonl`:
foreground `slot run` rows with `end: ceiling` and a grant between `at_ms -
waited_ms` and `at_ms` (t08's test; 15 on 2026-12-10, target 0 for callers that
now detach), detached workers' outcomes (`<slots dir>/detached/*.log` ending
`exited 0` / `75` / `143`, or no exit line), and the `why` values on `timeout`
rows. The agent judges, on request. Decides: whether callers (agents,
greenbelay's advice) need to be pointed at `--detach`, and whether 1800 s fits
the wait times seen.

## Look at

- t08's Resolution (the recipe), t39's Resolution, and `waits.jsonl`.

## Answer looks like

A table beside t08's, a verdict on the Destination's "never times out while the
line moves", and follow-ups filed for what is left.
