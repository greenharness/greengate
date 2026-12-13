---
status: approved
branch: prog/follow-ups/f58-stamp-skipped-commit-twin
repos: [greengate]
ticket: greengate:follow-ups/f58-stamp-skipped-commit-twin
---
# `run --stamp <short name>` pairs a skipped commit-time twin

## Problem

`skip cargo-test` plus a `pre-commit cargo-test` declaration: `greengate run
--stamp cargo-test` exits 4. `twin_of` and `token_for` in `run_stamp.rs` read
`blocking_commit_decls`, which drops skipped declarations, so the push twin
finds no commit-time twin, runs on its own, and has no push ref to judge.
Reproduced by a test (`skip check` on the paired repo: exit 4, "no push ref").

## Phase 1 — one PR

- `hooks/run_tests.rs`: `blocking_commit_decls` keeps its meaning (what a
  stage runs and owes); add `paired_commit_decls`, the same filter without the
  skip list, for stamping by name.
- `run_stamp.rs`: `token_for` and `twin_of` use it. `default_gates` and every
  stage keep the skip-aware form, so a skip still removes the gate from a bare
  `run --stamp` and from commits.
- Test in `tests/it/run_stamp.rs`: skipped commit twin, `run --stamp check`
  exits 0 and the tree note holds `check@`.

Verification: `cargo test -p greengate --test it run_stamp`, then the repo gates.

## After

Once a release carries it, file one ticket per repository (greenbelay, relais,
greengate) to move `relais.toml` back to `cargo-test`.
