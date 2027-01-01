---
status: in-progress
branch: prog/follow-ups/indigo-tower-greengate-cluster-gates-and-land-tests-red-under
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/indigo-tower-greengate-cluster-gates-and-land-tests-red-under
plan-id: p-01MB930XWR164ZQMCK6FCF2CKQ
---
# indigo-tower: the start wait bounds the polling, not each `get pods`

## Review panel

👉 **Decide:** none — approve if the start wait should end the polling, never a call in flight.
**Changed by review:** paired before/after runs; the new `startWait` bound documented; a `changes/` fragment.
📍 greengate · 1 phase · 930 words · next: land the plan commit, then the fix. Panel: backend, lang:rust, tui, unix.
**Verdicts:** 3 approve-with-changes, 1 approve; 2 carried; words 718 → 930 (×1.30); growth fixes wrong statements; codex (gpt, high) approve-with-changes, 2 carried.

## Picture

```
run_in ── wait_for_fetch(until = now + startWait)
            poll until `until`:
              before: kubectl get pods, cut at `until` (1 s in tests)
                      slow answer → Call::TimedOut → Unreachable
                      → "the cluster did not answer", every cluster gate
                        of the hook runs here, the test's assertion fails
              after:  kubectl get pods, CALL_SECS within the run's deadline
                      (kubectl's own --request-timeout=10s ends it first)
                      slow answer → read; `until` passed → "not Running
                      within N s" only when the pod really was not Running
```

The picture shows where one `get pods` call was cut before the change
and what bounds it after.

## Goal

Ticket indigo-tower (decisions follow-ups): 42 tests, mostly `cluster_gates`,
`detached_cluster` and `flows::land`, were red in a full `cargo test` of
greengate's main under a load of 170 to 490 (f565, 2026-12-22). Group them by
cause, fix each cause in greengate or name and file it, and show a run under
load with them green.

## Findings (measured 2027-01-01, `51c4fc8eb`)

- **Reproduced without loading the host.** `taskpolicy -b` (background QoS:
  CPU and I/O throttled for the test binary's tree only) on
  `it cluster_gates::` at a host load of 22 to 700: 6 of 30 failed
  (`a_cluster_pass_is_attested_on_linux_and_not_in_the_laptop_block`,
  `a_push_twin_reuses_its_commit_twins_cluster_pass`,
  `a_push_twin_with_another_command_runs_itself`,
  `the_job_spec_carries_every_required_field`,
  `every_non_pass_reruns_the_gate_locally`,
  `repeated_pushes_of_one_tree_do_not_grow_its_note`). Every failure's output
  holds `the cluster did not answer (kubectl timed out)` or follows from it
  (no bundle written, a local run counted, no cluster note). A first run with
  200 `yes` processes (load 700) failed 11 `cluster_gates`, 4
  `detached_cluster` and 1 `flows::land` test among 27 before it was stopped at
  another session's request; its failure messages were not reached.
- **The cause.** The fixture sets `greengate.cluster.startWait 1`
  (`Cluster::untrusted`, shared by `detached_cluster` through
  `Cluster::attesting`). `wait_for_fetch` passed its `until` (now + start wait)
  as the deadline of each `pod_facts` call, so every `kubectl get pods` was cut
  at 1 s (`secs_left` floors at 1). The fake `kubectl` is a shell script of
  several `cat`/`grep`/`sed` forks; on a throttled or loaded host one call
  takes over a second, `capture` returns `Call::TimedOut`, `pod_facts` maps it
  to `Fallback::Unreachable`, and the hook runs every cluster gate here.
- **It is a product bug too.** With the default 30 s start wait, a `get pods`
  begun near the end of the wait is cut to the seconds left, and a slow
  apiserver then reads as unreachable (`UNREACHABLE` set, the hook's other
  cluster gates sent home) instead of "the pod was not Running within 30 s".
- `detached_cluster:: flows::land` under `taskpolicy -b`: 69 of 69 passed on
  the unfixed `51c4fc8eb`. The land failure at load 700 is not reproduced and
  its message was lost; no second cause is named. The 4 `detached_cluster`
  failures at load 700 are likewise unattributed (their messages were not
  reached): this change is not shown to fix them. If they or the land failure
  do not recur in the runs under Verification, the ticket's Resolution says so
  and files them.
- Placement is not a cause: the fixture pins `GREENGATE_PLACEMENT_RATIO=900`
  (f305), so the gate goes to the cluster at any host load.

## Phases

- **Phase 1** (greengate):
  - `crates/greengate-runtime/src/cluster.rs`: `wait_for_fetch` takes the
    run's `deadline` beside `until`; `until` ends the polling, each
    `pod_facts` call gets `CALL_SECS` within `deadline`. The one caller,
    `run_in`, passes its `deadline`. Worst case for the wait becomes
    `startWait` plus one call, within the run's deadline: kubectl's own
    `--request-timeout=10s` ends a real call first (`CALL_SECS` 20 is the
    outer bound), so about 40 s by default; a hung apiserver with a short
    `startWait` reads unreachable after that one call, not at `startWait`.
  - `docs/configuration.md`, the `greengate.cluster.startWait` row: the wait
    ends the polling; the last `get pods` may finish after it, and a `Running`
    answer from that call is accepted.
  - `crates/greengate/tests/it/cluster_gates.rs`: new
    `a_get_slower_than_the_start_wait_still_passes_on_the_cluster`: the
    fake's `get_sleep` is 2 s against the fixture's 1 s start wait, and the
    gate must still pass on the cluster with no local run and no fallback
    logged. Red on the unfixed code ("kubectl timed out"), green after; no
    load needed.
  - `changes/cluster-start-wait-bounds-polling.md` (patch): a `get pods` slower
    than what is left of `greengate.cluster.startWait` is now read, no longer
    reported as the cluster not answering.
  - The existing "Pending past the start deadline" case keeps its message
    `not Running within 1 s`: a pod that stays pending still ends the wait.

The ticket's Resolution (`status = "closed"`) lands in decisions as its
own pull request on the same branch name, after this one merges.

## Verification

- `cargo test -p greengate --test it cluster_gates::a_get_slower` red with
  `pod_facts(kube, uid, until)` restored, green with the fix.
- `cargo test -p greengate-runtime --lib cluster::` passes.
- Under `taskpolicy -b`: `it cluster_gates:: detached_cluster:: flows::land`
  with the fix, all pass (before: 6 of 30 `cluster_gates` red). Run the
  unfixed `51c4fc8eb` back to back with it, and record the host load and the
  failure count of both; the pair counts only if the unfixed run is red.
- Under `taskpolicy -b`: the whole `it` binary once with the fix; every
  `cluster_gates`, `detached_cluster` and `flows::land` test green. Any other
  red test is recorded with its message and filed, not fixed here.
- The push gates through `greengate land`.

## Non-goals

- No host-wide load generator again: it turned other sessions' timing tests
  red. Background QoS throttles only this test tree.
- A `get` cut at the run's own deadline in `wait_for_gate` or `wait_for_job`
  still reads as unreachable; file it as a follow-up.

## Code review

- greengate: backend, lang:rust (unix, tui, architect left out: no output or exit-code change; the `startWait` timing bound changes and is documented)


## Full reviews (reference)

Round 1 (sonnet):
- backend, approve-with-changes, 47k, 38 s: #1 unattributed `detached_cluster`/land failures (accepted); #2 paired before/after runs (accepted); #3 worst-case bound (accepted, merged with lang:rust#2); #4 `changes/` fragment (duplicate of lang:rust#1); #5 `wait_for_gate`/`wait_for_job` cut at the run deadline (accepted, filed).
- lang:rust, approve-with-changes, 43k, 151 s: #1 `changes/` fragment (accepted); #2 kubectl's `--request-timeout=10s` and the `startWait` docs row (accepted).
- tui, approve-with-changes, 30k, 35 s: #1 docs row and Code review line (duplicate of unix#1, lang:rust#2); #2 worst-case silence (duplicate of backend#3).
- unix, approve-with-changes, 25k, 24 s: #1 docs row, bound, Code review line (accepted: its Code review line); #2 release note (duplicate of lang:rust#1).

Round 2 (sonnet):
- backend, approve-with-changes, 62k, 21 s: round 1 resolved; new medium: the hung-apiserver sentence is wrong (kubectl's own timeout exits non-zero, `Refused`, read as not proved) — carried into implementation.
- lang:rust, approve-with-changes, 52k, 14 s: same point, low — carried.
- tui, approve-with-changes, 38k, 15 s: same point, medium — carried.
- unix, approve, 35k, 8 s.

Codex (high effort), approve-with-changes: #1 polling may start one more call after `until` when the 500 ms sleep crosses it (medium, carried: behaviour older than this change); #2 no slow-Pending case (medium, carried: implementation adds it).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=2f875b47596e -->
