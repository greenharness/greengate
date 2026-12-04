---
status: done
branch: prog/follow-ups/f14-cluster-gates-concurrent-flake
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f14-cluster-gates-concurrent-flake
plan-id: p-01M90DQ0GDJ8AMTZQ82FRA57B5
---
# f14: close the concurrent-gates flake as already fixed

## Review panel

👉 **Decide:** none — approve if the O_EXCL fix already merged explains both red runs.
📍 greengate · 1 phase · next: Phase 1. Panel: backend (sonnet).
**Changed by review:** the Goal names the uutils `mkdir` cause; Verification gains a CI-history check, the local run labelled weaker.
**Verdicts:** round 1 approve-with-changes; round 2 approve-with-changes; 2 carried (CI evidence is by job status for all 74 runs; phase wording); words 208 → 300 (×1.44, fixes to an unverifiable check); remove 0, merge 0.

## Goal
Close ticket f14 with its evidence. The two red runs (2026-11-26 and 2026-11-28) came from the fake `kubectl` in `crates/greengate/tests/it/cluster_gates.rs`, which took a Job name with a `mkdir` guard that let two concurrent creates both succeed (the ubuntu runner's uutils `mkdir` returned success on an existing directory, per the comment at `cluster_gates.rs:24-28`). Both gates then got slot 0 and the second overwrote `job-0.json`, so gate `a` saw the other gate's annotation and fell back ("not the Job this run created"). The fake now takes the name with `set -C` (O_EXCL), merged 2026-11-30 as #582 (ticket f145), after both red runs. The production slot name needs no run id: on `AlreadyExists` the real code takes the next slot.

## Non-goals
No change to production code or to the test.

## Code review
- greengate: none — markdown only

## Phases
- [x] Phase 1 — re-measure the test under load, then write the Resolution in `docs/programmes/follow-ups/f14-cluster-gates-concurrent-flake.md` (`status = "closed"`).

## Verification
- CI history since #582 merged (2026-11-30 04:30): `gh run list --workflow CI` shows 74 successes and 8 failures; `gh run view <id> --log-failed` on the 8 shows `concurrent_gates_each_get_their_own_job` as `ok` in the two runs that list it, both among the 8 failures (the failures are other tests), so 0 red runs of it. Expected 0. Actual: 0.
- A local run is a weaker check, since the old fault was the runner's uutils `mkdir` and a local `mkdir` never had it: `cluster_gates::concurrent_gates_each_get_their_own_job`, 50 runs of the test binary under 6 busy loops (macOS). Expected 50 passes. Actual: 50 of 50.

## Decision log
- 2026-12-04 — no code change: the race was the fake's guard, already fixed by #582; the ticket's "should the slot name carry the run's id?" is answered no.

## Implementation review
- implementation-review (opus): approve-with-changes; fixed the unticked phase and the 72-vs-74 miscount; carried: the ticket's `repos = ["amont"]` stays (predates the change).

<!-- panel: repos=greengate reviewers=backend body-sha=520bb077a021 -->
