+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["amont"]
+++
# `cluster_gates::concurrent_gates_each_get_their_own_job` is flaky on CI

## Question

On release PR #534 (only a version bump and a CHANGELOG move), `hooks
(ubuntu-latest)` failed `cluster_gates::concurrent_gates_each_get_their_own_job`
(`crates/greengate/tests/it/cluster_gates.rs:790`): gate `a` fell back to a
local run because "greengate-gate-slot-0 is not the Job this run created";
the rerun passed. Do two concurrent gates race for the same fake Job name, and
should the slot name carry the run's id?

## Look at

- Run 45901494242, job 140188252433 (2026-11-26).
- Seen again on host-slot-admission t15's phase-2 PR #542: run 46108402881,
  attempt 1, job 140866369532 (`hooks (ubuntu-latest)`, 2026-11-28), the
  same assertion at `cluster_gates.rs:790`; the rerun passed.
- The fake kubectl in the test and how it names `greengate-gate-slot-<n>`.

## Answer looks like

A merged change after which the test passes 50 runs in a row under load,
or the race named and fixed.

## Resolution

gist: both red runs were the fake kubectl's `mkdir` name guard, fixed by #582 (f145) on 2026-11-30; no code change, and the slot name needs no run id.

The fake took a Job name with `mkdir`, and the runner's uutils `mkdir` returned success on an existing directory, so two concurrent gates both got `greengate-gate-slot-0`. The second create overwrote `job-0.json`, gate `a` read the other gate's annotation, and the run fell back with "greengate-gate-slot-0 is not the Job this run created". Both red runs (2026-11-26, 2026-11-28) predate ec4349a7 (O_EXCL via `set -C`, 2026-11-30), which also added `the_fake_accepts_one_of_two_concurrent_creates_of_a_name`. The real code already moves to the next slot on `AlreadyExists`, so a run id in the name would change nothing.

Evidence after the fix: CI runs since 2026-11-30 04:30: 74 successes, 8 failures; the two failed runs whose logs name the test show it `ok`, so no red run of it (the other 72 successes count by job status only). Locally, 50 of 50 passes under 6 busy loops (macOS, a weaker check: the fault was the runner's `mkdir`). Plan: `docs/plans/2026-12-04-cluster-gates-concurrent-flake.md`.
