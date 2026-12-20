---
status: active
branch: prog/follow-ups/f306-greengate-tree-gates-second-load-test
repos: [greengate]
adrs: [ADR-0022, ADR-0024]
ticket: decisions:follow-ups/f306-greengate-tree-gates-second-load-test
plan-id: p-01MAAVHJ91CQ6WE0Z778S9AMNP
---
# Tree-gate tests wait for the verdict they assert

## Review panel

👉 **Decide:** none — approve if a 15 s slack budget in four non-slack tests is the right fix.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-5), codex.
**Changed by review:** tests named, one helper; `finish()` cited as a polling budget; calibration against ADR-0113.
**Verdicts:** 4 approve after the Codex delta; 9 carried; words 458 → 767 (×1.67, decided-by: agent (ADR-0080)); remove 0, merge 0.

## Picture

```
commit ── checks ──┐ finish(): wait ≤ slack for gates
gate  ── snapshot ─ sh ─ verdict
before: slack 2 s × 0.25 = 0.5 s real   → late verdict = "still running"
after:  slack 60 s × 0.25 = 15 s poll    → finish returns at the verdict
```

After its checks the commit polls for its gates until the slack runs out,
then cancels and joins the rest. The four tests raise that polling budget
above the measured delay, so the verdict they assert is in.

## Goal

The `tree_gates` tests that assert a gate's verdict, but whose subject is not
the slack, wait for that verdict instead of racing the default slack. Under
load they read the same as when run alone. Closes greengate f18's second test.

## Diagnosis (reproduced 2026-12-20/21)

- The default `greengate.treeLintSlack` is 2 s. At the test clock scale 0.25
  that leaves a gate 0.5 s of real time after the commit's checks. A gate that
  starts late on a loaded host reads `<gate> — still running when the commit
  was ready` and goes unstamped.
- Alone, at load 42 to 160, `tree_gates::` passed 10 of 10.
- Stressed (4 concurrent module runs plus 12 CPU burners, load 24 to 470),
  21 runs completed. The failures were `an_ignored_module_outside_the_allow_list_withholds_the_proof`
  18, `a_tree_that_moves_during_the_run_is_withheld` 14,
  `a_reword_keeps_the_tree_proof` 12 and `tree_lint_lines_fit_eighty_columns`
  10. Every message was "still running when the commit was ready".
- The two tests that already set `treeLintSlack 60` (`a_failing_tree_gate_…`,
  `a_proven_tree_is_attested_on_push`, the #314 pattern) failed 0 of 21. So
  did `a_killed_amont_leaves_no_gate_running`, f18's third suspect.

## Behaviour

Test only. A helper, `fn verdict_in_before_commit(r: &Repo)`, sets
`greengate.treeLintSlack 60` and holds the comment: the verdict must be in
before the commit is; this test is not about the slack; a late gate would
replace the verdict lines it asserts with "still running". The four tests
call it right after their repo setup (`repo_with`, `attesting`, or the
allow-list config), before their first commit with a warm gate, so every
later commit in the test is covered:
`an_ignored_module_outside_the_allow_list_withholds_the_proof`,
`a_tree_that_moves_during_the_run_is_withheld`,
`a_reword_keeps_the_tree_proof` and `tree_lint_lines_fit_eighty_columns`.

`finish()` (`tree_lint.rs:628-647`) polls every 20 ms while any gate thread
is unfinished and the slack has not elapsed, so a gate that finishes
returns it at once: the unused slack costs nothing. The slack is a polling
budget, not a bound on the commit: a hung gate is cancelled after 15 s of
real time (the 60 s slack scaled by 0.25), then the runner's termination
grace and the join add time, and it reads "still running when the commit
was ready". No test adds an outer wait (ADR-0040).

## Non-goals

- `a_gate_runs_behind_a_long_check_…`, `an_unmeasured_covering_check_…` and
  `a_slow_tree_gate_is_cancelled_…`: the slack and the cover are their
  subject, and a large slack would hollow out what they assert. They failed
  13, 10 and 1 of 21 under the same stress. Filed as a follow-up: they need
  an ordering signal from the product, not another margin.
- Any product code change.
- `a_hanging_version_probe_never_delays_the_commit` (slack 1): not seen
  failing in the 21 stressed runs.
- The 80-column check of the "still running when the commit was ready"
  line: `tree_lint_lines_fit_eighty_columns` reached it only when it flaked.
  Filed as a follow-up for the slack's own tests.

## Code review

- greengate: lang:rust (backend, unix left out: test-only, no product path; tui left out: the 80-column test gains only a config call)

## Verification

- Input: the diagnosis's stress profile (4 concurrent module runs plus 12
  CPU burners), 21 runs on this branch, inside one `greengate slot run`. A
  run is one `cargo test` whose exit status is read unmasked. Baseline
  (origin/main, above): the four failed 10 to 18 of 21. Expected: 0 of 21
  on the four, stated as "no failure observed", each test's result kept
  apart from the module's exit status. Actual: recorded here when measured.
- Calibration (ADR-0113): the slowest whole-commit wall time of the four
  tests across those 21 runs, printed by a scratch timer in `commit()`
  that is not committed, must be
  at most half the 15 s budget. The stress profile is harsher than the
  pre-commit gate (load up to 470 against the gate's slot-limited host), so
  it bounds the gate's conditions from above. One full suite under the
  real pre-commit gate and CI's runs cover the gate's own conditions. If the
  bound does not hold, the setting is revised from the measurement.
- `tree_gates::` alone, wall time before and after: unchanged within noise.
- `cargo test -p greengate --test it -- tree_gates::` alone: green.
- `cargo clippy -p greengate --tests -- -D warnings`: clean.

## Verification results (2026-12-21)

- Stress on this branch (`/tmp/f306-scripts/stress.sh` inside one
  `greengate slot run`), 21 module runs, load 235 to 482, each `cargo test`
  exit read unmasked: the four tests failed 0 of 21 each, so no failure
  was observed (baseline on origin/main, at load 24 to 470: 18, 14, 12 and 10
  of 21). Failures in that run were all outside the plan:
  `an_unmeasured_covering_check_counts_as_cover` 4 and
  `a_slow_tree_gate_is_cancelled_at_the_slack_and_never_stamps` 4 (the pid
  file was missing at `tree_gates.rs:224`). `a_gate_runs_behind_a_long_check_…`
  failed 0 of 21.
- Calibration: the slowest commit timed by the scratch timer was 5,864 ms
  (`a_reword_keeps_the_tree_proof`; `an_ignored_module…` 4,400 ms;
  `a_tree_that_moves…` 4,066 ms). That is under the 7.5 s bound,
  measured on three of the four tests: `tree_lint_lines_fit_eighty_columns`
  commits through its own `no_color`, so the timer did not cover it, and
  its bound is not measured. The timer was removed before the commit, and
  `git diff` holds no `F306_COMMIT_MS`.
- Wall time of `tree_gates::` alone before and after: **not measured**. On
  this branch it passed 22 of 22 in 65 s at a falling load of 195, against
  32 to 38 s before at load 42 to 160. That is not like-for-like, and the
  expectation "unchanged within noise" was not observed. Two quiet reruns
  through `greengate slot run --max-wait 300` exited 75: no slot freed,
  with the load climbing back to 322.
- `cargo clippy -p greengate --tests -- -D warnings`: clean.

## Phases

- [x] Phase 1: `crates/greengate/tests/it/tree_gates.rs`

## Full reviews (reference)

- backend (round 1 approve-with-changes, 21k, 22 s; round 2 approve): verification spec, placement, code-review reasons, all applied. Carried: the two inline `treeLintSlack 60` tests keep their line (a later cleanup).
- lang:rust (round 1 approve-with-changes, 19k, 21 s; round 2 approve): name the four tests, one helper, 21 of 21 with the slowest time. Carried: "60 s unscaled" wording.
- tui (round 1 approve-with-changes, 15k, 17 s; round 2 approve-with-changes): the "still running" line's width is filed as a follow-up; comment wording; 21 of 21; `a_hanging_version_probe…` named. Carried: the helper runs before the first commit with a warm gate (in `an_ignored_module…` the first commit is withheld by the snapshot check before any gate runs).
- unix (round 1 approve-with-changes, 13k, 11 s; round 2 approve): hung gate at 15 s, `finish()` cited, a run defined. 60 runs rejected (host load). Carried: the slack helps only a stampable commit (each of the four asserts on one); "60 s scaled by 0.25" wording.
- codex (approve-with-changes): high, ADR-0113 calibration (accepted as the Calibration bullet, measured on the stressed runs); medium, 15 s is a polling budget (accepted). Delta: all four seats resolved. Carried: "once every gate has finished" wording (rust); helper before the first commit with a warm gate (tui); the stampable caveat in Behaviour (unix; each of the four asserts on a stampable commit); record the gate-run commit time in Actual (backend).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=205b1ffed358 -->
