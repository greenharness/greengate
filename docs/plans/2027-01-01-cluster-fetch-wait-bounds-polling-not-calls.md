---
status: done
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


## Outcome

Measured 2027-01-01 on this Mac (12 threads), every run under
`taskpolicy -b` (background QoS on the test tree only; the host load stayed
5 to 30). The first runs called the `it` binary bare, which skips
`.cargo/config.toml`'s `[env]` (host slots off, sandboxed git config, clock
scale 0.25); their `ship`, `test_tmpdir` and `busy_defers` failures came from
that and are not counted. The runs below go through `cargo test`.

- **Pair, `cluster_gates::`, back to back**: unfixed `51c4fc8eb` 1 of 30 red
  (`every_non_pass_reruns_the_gate_locally`, "the cluster did not answer:
  kubectl timed out"), fixed 0 of 32 red on the first try. Earlier bare-binary
  pairs gave 8 of 30 red unfixed and 0 of 32 fixed.
- **Regression test**: `a_get_slower_than_the_start_wait_still_passes_on_the_cluster`
  red with `pod_facts(kube, uid, until)` put back ("kubectl timed out"), green with the fix.
  `a_slow_get_of_a_pending_pod_still_ends_the_start_wait` (Codex#2) is green.
- **A second cause in `cluster_gates`**: the `interrupted` tests wait 30 s
  for the fake's first call, and on the throttled host the hook took longer
  ("timed out waiting for get-started", 4 of 4 in the unfixed bare run). A
  120 s bound was tried and reverted at the implementation review
  (`tests.holds-under-load` asks for the slowest of 5 measured runs, and only
  a lower bound was measured); it is named here and filed by the fold.
- **Full `it`, fixed, through cargo**: 1132 passed, 36 red in 4902 s (land 10, ship 23, one each below);
  `cluster_gates` 0 red. The remaining red tests come from other causes, which
  are named here and filed by the fold:
  - `flows::land` (10): the base check's git window is
    `clock::scaled(CARRY_WINDOW)`, 10 s × 0.25 = 2.5 s in tests. Git missed
    it, and the land printed "base check unfinished: git did not answer in
    time; base check skipped" and landed where the test expects a refusal.
    The dry run's fixed `DRY_RUN_WINDOW` (2 s) fails the same way.
  - `ship` (23): ship's scaled bounds ("git fetch … did not finish in time",
    "a signal waits for it, up to 2s", a deadline 8 s away).
  - `detached_cluster::every_non_pass_collects_nothing_and_logs_one_line`, and
    `cluster_gates::every_non_pass_reruns_the_gate_locally` in one fixed run:
    one fake `kubectl` call (a shell script of about 15 forks) took longer
    than the product's fixed `CALL_SECS` (20 s) or `LABEL_DELETE_SECS` (5 s).
  - `busy_defers::a_busy_push_waits_one_slot_wait_not_one_per_gate`
    (`waited_ms [901, 547, 847]`) and
    `audit::a_timed_out_directory_does_not_drop_another_directorys_findings`:
    single timing assertions.
- **Carried review findings.** Three seats saw the same error in the
  hung-apiserver sentence in Phases. When kubectl's own
  `--request-timeout=10s` ends a call, kubectl exits non-zero, which is
  `Call::Refused`, and greengate reads it as "kubectl get pods: …"
  (not proved), not as unreachable. Only a call still running at `CALL_SECS`
  reads as unreachable, so the wait is at most `startWait` + 20 s. The docs
  row and the `changes/` fragment say "up to 20 s more". Codex#1: a poll can
  start one more `get pods` after `until` when its 500 ms sleep crosses it.
  That behaviour is older than this change and is left as it is.
- **Against Verification.** The full-run criterion is not met: `cluster_gates`
  is green, while `flows::land` (10) and `detached_cluster` (1) still have
  red tests from the causes named above. A targeted three-module run with the
  fix was recorded only under the doubled throttle (two runs at once), which
  is not counted. `cargo test -p greengate-runtime --lib cluster::` passed
  (179 s). Beyond Phase 1, from the implementation review: `wait_for_fetch(kube, uid, wait, deadline)`
  derives its own `until`, so two `Instant`s can no longer be swapped.
- Host-wide load (200 `yes`, load 700) was stopped at another session's
  request after 27 min; none of its results are used.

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

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=491147de9278 -->
