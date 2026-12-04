---
status: active
plan-id: p-01M90TFX47RYZPH50MQJ0AVM70
branch: prog/follow-ups/f25-rehearsal-tests-import-order
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f25-rehearsal-tests-import-order
---
# f25: tidy the imports of `rehearsal.rs`'s tests

## Context

host-slot-admission t30's review (low) found the test module's imports out of
order in `crates/greengate-runtime/src/rehearsal.rs`: `use super::prepare_failure`
is redundant beside the glob, and `use super::*` sits below the first test.

## Change

- In `mod tests`, `use super::*;` leads the imports, then `use greenharness_slots::WaitEnd;`.
- The redundant `use super::prepare_failure;` is dropped; the glob covers it.
- `a_failed_prepare_names_its_cause` moves below the imports. Its body is unchanged.
- Nothing outside `mod tests` changes.

## Verification

- `cargo test -p greengate-runtime --lib rehearsal` passes all 8 tests, including
  `rehearsal::tests::a_failed_prepare_names_its_cause`.
- `cargo clippy -p greengate-runtime --all-targets -- -D warnings` is clean.
- `cargo fmt --all -- --check` is clean.
- `git diff --stat` shows only `crates/greengate-runtime/src/rehearsal.rs`, with hunks limited to the `mod tests` imports and the move of `a_failed_prepare_names_its_cause`; `cargo test -p greengate-runtime --lib rehearsal -- --list` names the same 8 tests before and after.

## Review panel

👉 **Decide:** none — approve if the change is only the test-module import tidy.
📍 greengate · 1 PR · next: commit the plan, then the code, then the implementation review. Panel: architect, backend, language (rust), po, tui, unix, all sonnet; Codex (gpt-6-astra) last.
**Changed by review:** a `git diff -U0` hunk check added; the Code review reason reworded.
**Verdicts:** 5 approve, 1 approve-with-changes (backend), round 2 approve; 1 low carried into implementation; words 170 → 211 (×1.24); remove 0, merge 0.

## Non-goals

- No change to the tests' bodies, to the module's code, or to any other file.

## Code review
- greengate: backend, lang:rust, architect (unix, tui left out: test-module imports only; no unix or tui code touched)

## Decision log

- The ticket names `repos = ["amont"]`, but the file lives in greengate; the plan
  is landed in greengate.

## Full reviews (reference)

- backend (sonnet): round 1 approve-with-changes, two low findings applied (Verification input/expected/actual, Code review reason); round 2 approve, one low carried: check hunks with `git diff -U0`. 13.8k tokens, 9 s; round 2 13.6k tokens, 6 s.
- architect (sonnet): approve; one low, a repos note already in Decision log, rejected. 12.0k tokens, 6 s.
- language, rust (sonnet): approve; two low, both rejected (a name check adds nothing the 8-pass run misses; the explicit WaitEnd import is the ticket's ask). 12.0k tokens, 5 s.
- po (sonnet): approve; two low, both rejected (duplicate of backend's edit; repos note already in Decision log). 10.7k tokens, 6 s.
- tui (sonnet): approve, no findings. 10.4k tokens, 3 s.
- unix (sonnet): approve, no findings. 10.4k tokens, 4 s.
- codex (gpt-6-astra, high): approve, no findings; read-only, worktree unchanged. Tokens not reported.

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,architect,language,po,tui,unix,codex body-sha=9db7b7df6270 -->
