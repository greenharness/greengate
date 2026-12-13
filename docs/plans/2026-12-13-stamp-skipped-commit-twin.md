---
status: approved
branch: prog/follow-ups/f58-stamp-skipped-commit-twin
repos: [greengate]
ticket: greengate:follow-ups/f58-stamp-skipped-commit-twin
plan-id: p-01M9PHXGVST29JNA7C07AAZT36
---
# `run --stamp <short name>` pairs a skipped commit-time twin

## Review panel

👉 **Decide:** none — approve if a by-name stamp may pair a skipped commit-time twin.
📍 greengate · 1 phase · 1 PR · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** verdict_ids uses the paired filter; second (bare-run) test; explicit-run non-goal.
**Verdicts:** 4 approve-with-changes then 2 approve, 2 approve-with-changes (medium, carried: verdict_ids test, node check, docs sentence); words 204 → 336 (×1.6, review-driven).

## Problem

`skip cargo-test` plus a `pre-commit cargo-test` declaration: `greengate run
--stamp cargo-test` exits 4. `twin_of` and `token_for` in `run_stamp.rs` read
`blocking_commit_decls`, which drops skipped declarations, so the push twin
finds no commit-time twin, runs on its own, and has no push ref to judge.
Reproduced by a test (`skip check` on the paired repo: exit 4, "no push ref").

## Phases

### Phase 1 — one PR

- `crates/greengate-runtime/src/hooks/run_tests.rs`: `blocking_commit_decls` keeps its meaning (what a
  stage runs and owes); add `paired_commit_decls`, the same filter without the
  skip list, for stamping by name (one shared filter body; `blocking_commit_decls` = paired minus skipped).
- `crates/greengate-runtime/src/run_stamp.rs`: `token_for`, `twin_of` and the PreCommit branch of `verdict_ids` use it (otherwise a skipped commit check gets no shared push verdict). `default_gates` and every
  stage keep the skip-aware form, so a skip still removes the gate from a bare
  `run --stamp` and from commits.
- Test in `crates/greengate/tests/it/run_stamp.rs`: skipped commit twin, `run --stamp check`
  exits 0 and the tree note holds `check@`. Second test: with `skip check`, a bare `run --stamp` stamps nothing for `check` ("no gate to stamp here"): a skip still removes the gate from defaults and stages. Both assert stderr has no "no push ref" text on the exit-0 run.

Verification: (a) with `skip check` and a paired `pre-commit check`, `greengate run --stamp check` -> expected exit 0 and a tree note holding `check@`, previously exit 4 "no push ref"; (b) a bare `greengate run --stamp` in the same setup -> expected no `check` stamped; (c) `cargo test -p greengate --test it run_stamp` passes, then the repo gates.

## Non-goals

No change to what a stage runs or owes (stamping by name is an explicit run, not a skip bypass); no `relais.toml` move here.

## Code review
- greengate: backend, lang:rust (unix, tui left out: no CLI surface change)

## After

Once a release carries it, file one ticket per repository (greenbelay, relais,
greengate) to move `relais.toml` back to `cargo-test`.

## Full reviews (reference)

Round 1: backend, lang:rust, tui, unix all approve-with-changes (accepted: verdict_ids, verification wording, second test, non-goal; tui skip-overridden text rejected). Round 2: tui, unix approve; backend, lang:rust approve-with-changes, medium findings carried into implementation (a `verdict_ids` assertion, confirm node ran, a docs sentence).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=dd563904a736 -->
