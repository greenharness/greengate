---
status: active
branch: prog/follow-ups/f499-greengate-tree-gates-cover-slack-ordering-signal
repos: [greengate]
adrs: [greengate:ADR-0024]
ticket: decisions:follow-ups/f499-greengate-tree-gates-cover-slack-ordering-signal
plan-id: p-01MB6S7AERVV42WHC05GF7J4R9
---
# Tree gates ordering signal

## Review panel

📍 greengate · 1 phase · 558 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6), codex.
**Verdicts:** 3 approve, 1 approve-with-changes; 1 carried; words 413 → 558 (×1.35).
👉 **Decide:** none — approve if a declared test check is a good enough ordering signal.
**Changed by review:** stale gate pid removed; teaching commit runs at slack 60; an expired wait says why.
📄 Full reviews: [reviews](2026-12-31-tree-gates-ordering-signal.reviews.md)

## Picture

```
commit -+- gate:  probe - run gate.sh (writes pid) - exit - reaped
        +- check: wait for that pid to go - own work - done -> slack starts
```

The slack starts only after the check ends. In the two cover tests the check
ends after the gate; in the slow-gate test it ends while the gate still runs,
once the gate's child has its pid.

## Goal

The three `tree_gates` tests whose subject is the cover or the slack stop
failing on a loaded host. Each awaits the gate's state instead of racing it.

## Non-goals

- No product change: `crates/greengate-runtime` is untouched.
- No change to the `treeLintSlack` of any commit under assertion, nor to the
  6 s cover or the 2 s gate.
- The other `tree_gates` tests (f306 fixed them) and `a_killed_amont_leaves_no_gate_running`.

## Code review
- greengate: backend, lang:rust, unix (tui left out: test-only, no output change)

## Behaviour

The signal is one the product already exposes: the slack starts when the
commit's declared checks have finished (`dispatch.rs`, `tree_lint::finish`),
and a declared check is a shell script. So the test's `suite` check decides
when the slack starts.

- `a_gate_runs_behind_a_long_check_…` and `an_unmeasured_covering_check_…`:
  the gate becomes `sh gate.sh`, which writes `.git/gate.pid` and then sleeps
  its 2 s. The check waits for a non-empty pid file and for `kill -0` on that
  pid to fail (amont has reaped the gate), removes the file, then sleeps its
  6 s as before, so the gate's thread has that long to return. `warm` and the
  docs commit also run the gate, so the test removes the file before the next
  commit: no earlier run's dead pid ends the wait.
- `an_unmeasured_covering_check_…` only: the docs commit that teaches the
  gate its time runs with `treeLintSlack` 60, then the test restores 1. The
  recorded time is the gate's full run, above the slack, so treating
  unmeasured cover as 0 always skips the gate.
- `a_slow_tree_gate_is_cancelled_…`: a `suite` check waits until
  `node_modules/slow.pid` is non-empty, so the gate has its child before the
  10 s slack starts. The manifest holding the check is written before trust.
- A check whose wait expires (60 s) says what it waited for and exits 1, so
  the test's `{out}` names the cause.

## Phases

- [ ] Phase 1: the three tests await the gate, in
  `crates/greengate/tests/it/tree_gates.rs`; one commit.

## Decision log

- 2026-12-31: a test-only signal through a declared check, not a new product
  hook, because the ordering the tests need is already observable.
- 2026-12-31: the edit is made by hand, not through relais: one test file.

## Verification

Per phase: what is driven → what should be observed → what was observed.

- Baseline, `origin/main` `8a95e1c37`: 24 runs of `tree_gates::`, 4 at a time,
  beside 12 `yes` burners, load 95 to 414 → failures → cover test 1: 24 of 24,
  unmeasured cover: 21 of 24, slow gate: 8 of 24 (pid file missing).
- Phase 1, same stress on the branch → each of the three: 0 failures → pending.
- Phase 1, a temporary `sleep 8` before the pid write in `gate.sh`, longer
  than the cover and the slack → both cover tests still pass → pending.
- Phase 1, mutant `unwrap_or(u64::MAX)` → `unwrap_or(0)` in `dispatch.rs` →
  the unmeasured-cover test fails → pending.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=72aed6f9a87d -->
