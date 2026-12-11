+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# relais's 1800 s admission budget runs out on a moving line

## Question

`admission_wait_seconds` (1800 s) is charged across all of a run's host-slot
waits. Run `run-661e815b8df8c-1329d` (2026-12-05 21:47 UTC) ended
`admission_wait_exhausted` ("queued for a lease for 1800s, the whole admission
wait budget") after 118 `waiting_for_slot` events whose position kept
changing (2, 0, 2, 1, 0) with admissions around it. The stall rule (t33) ends a
wait whose line does not move; this budget ends one whose line does. Should
the budget count only the time the line did not move, or should a run's
successive waits each get their own stall window and no shared total?

## Look at

- t16's and t34's Resolutions (the exhaustions counted since 2026-11-30).
- relais `crates/relais/src/verify/heavy.rs` (`Queue::charging`) and the run's
  `events.jsonl` under `~/.local/state/relais/runs/run-661e815b8df8c-1329d/`.
- relais's record `execution.resource-budgets`.

## Answer looks like

The rule chosen, with its reason, built and released in relais; then a count
over 7 days of `admission_wait_exhausted` runs whose host-slot line moved during
the wait, target 0.
