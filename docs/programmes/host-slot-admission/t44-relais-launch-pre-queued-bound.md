+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# relais's worker launch has no bound before a coordinator's first answer

## Question

[t40](t40-relais-cumulative-admission-budget.md) made the worker launch's
admission wait start at its first `Queued`, so time inside `gate.admit` before
that first answer is no longer charged to the admission budget (relais
v0.108.0, #847). A coordinator that never answers therefore has no bound at
the launch. Should the launch bound that time, and with what limit and reason,
or is the unbounded wait acceptable as it stands?

## Look at

- t40's Resolution (its Residual, rated low, carried from the plan's review).
- relais `crates/relais/src/runner/launch.rs` (the `gate.admit` loop) and
  `LazyWait` in greenlift-policy.

## Answer looks like

Either a bound on the pre-`Queued` time, its value and reason, built and
released in relais; or a recorded decision that none is needed, with the
reason, and the item closed.
