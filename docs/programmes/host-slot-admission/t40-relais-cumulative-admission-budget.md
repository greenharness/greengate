+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: relais's moving host-slot line no longer spends the cumulative admission budget: the worker launch's wait now starts at its first `Queued`, so a grant at once charges nothing (relais v0.108.0, #847).

Neither of the two rules in the question was needed: ADR-0015 already says a
moving host-slot line outlives `admission_wait_seconds` (the time past it is an
overrun, charged to the total only; the stall rule ends a wait whose line stops
moving). The run `run-661e815b8df8c-1329d` (v0.102.0) ended
`admission_wait_exhausted` through a defect, not that rule. Host-slot overruns
pin `admission_waited` one millisecond under the limit. The worker launch
(`crates/relais/src/runner/launch.rs`) then opened an eager, budget-bound `Wait`
around `gate.admit` (events: worker dispatched at 21:40:13, after the overrun
had reached 2059 s); it charges on drop even for an immediate grant, spent the
last millisecond, and the next host-slot tick at 21:47:00 saw `AdmissionWait`
and ended the run, worded as "still queued for host_slot at position 0".

Rule built: the budget is charged only for time really queued at the
coordinator. `LazyWait` (greenlift-policy) starts timing at its first tick; the
worker launch uses it. The coordinator queue's own exhaustion is unchanged (the
existing tests keep it), as are the stall window and the overrun accounting.
Test: `a_grant_at_once_after_an_overrun_spends_nothing`. A stub-gate runner test
was tried and did not discriminate (it passed with the eager wait too), so the
launch wiring is covered by implementation review. Plan:
`docs/plans/2026-12-11-lazy-model-work-admission-wait.md` in relais. Released as
relais v0.108.0 (PR #847, release #849; the release workflow concluded
`success` with all six archives and `SHA256SUMS`).

Baseline, 7 days to 2026-12-11: 2 runs ended `admission_wait_exhausted`, 1 of
them with an `admission_overrun` decision (the run above).

The 7-day count (the agent judges, on request). Recipe, run from 7 days after
the install of v0.108.0 here: over `~/.local/state/relais/runs/*/events.jsonl`
files modified in the last 7 days, take the runs whose `phase` `blocked` event
has reason `admission_wait_exhausted`, and count those that also carry a
`decision` event with `what = "admission_overrun"`. Target 0. A run that ends
`admission_wait_exhausted` there with host-slot waits only is a miss of this
fix. Sample size is small (2 per week), so a count of 0 is weak evidence; read
each remaining exhausted run's `waiting_for_slot` class (`heavy_local` is a
real coordinator queue, not this bug).
Follow-up (due 7 days after the v0.108.0 install): run that count.
Residual: time inside `gate.admit` before the first `Queued` is no longer
charged to the wait; no other bound was found for a coordinator that never
answers (low, carried from the plan's review).
