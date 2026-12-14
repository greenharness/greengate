+++
type = "task"
mode = "hitl"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# A real hook run places a `platform=any` gate by the load

## Question

f63 (greengate#734) made the laptop's `load5 / ncpu` place a `platform=any` gate (ADR-0024): to the cluster at 0.75 or more, back below 0.5. Its unit tests cover `cluster::decide` on real files, and the integration harness pins the signal with `GREENGATE_PLACEMENT_RATIO`, but no real pre-commit or pre-push hook has been run at a chosen load, because that needs a trusted cluster configuration on the machine. Does a real hook, in a repository with `executor cluster`, place the gate on each side of the thresholds, print one stderr placement line, and keep a run already placed where it is?

## Look at

- `adr/0024-a-platform-any-gate-is-placed-by-load.md` and f63's Resolution.
- `cluster::{place, decide, place_this_run}` and `load::ratio5_milli`.
- The trusted cluster configuration (`greengate.cluster.kubeconfig`, `greengate.cluster.image`) the person has to provide; mode is `hitl` for that reason.

## Answer looks like

A Resolution with the commands run and their output: one hook run at a ratio at or above 0.75 that creates a Job, one below 0.5 that runs on the laptop with no Job, and one in between that holds the last place. If the real run disagrees with the tests, a merged fix with a test.
