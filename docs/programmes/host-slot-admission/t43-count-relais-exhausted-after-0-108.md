+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
due = "2026-12-18"
repos = ["relais"]
+++
# Count relais's exhausted admission waits a week after v0.108.0

## Question

[t40](t40-relais-cumulative-admission-budget.md) fixed a moving host-slot
line spending relais's whole admission budget (relais v0.108.0, #847;
installed here 2026-12-11 13:38Z). Seven days after that install, over
`~/.local/state/relais/runs/*/events.jsonl` files modified in those days,
take the runs whose `phase` `blocked` event has reason
`admission_wait_exhausted`, and count those that also carry a `decision`
event with `what = "admission_overrun"`. Target 0. A run that ends
`admission_wait_exhausted` there with host-slot waits only is a miss of the
fix. The baseline is small (2 exhausted in the 7 days to 2026-12-11, 1 with
an overrun), so a 0 is weak evidence: read each remaining exhausted run's
`waiting_for_slot` class (`heavy_local` is a real coordinator queue, not this
bug). The agent judges, on request.

## Look at

- t40's Resolution (the defect and the recipe).
- `~/.local/state/relais/runs/` and `relais --version` (0.108.0 or later).

## Answer looks like

The count beside the baseline, one line per remaining exhausted run with its
class, a verdict on the Destination's "a job never times out while the line
ahead of it is moving" for relais, and follow-ups filed for what is left.
