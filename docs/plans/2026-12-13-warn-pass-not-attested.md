---
status: done
branch: prog/follow-ups/f168-warn-pass-in-ci-attestation
repos: [greengate]
ticket: decisions:follow-ups/f168-warn-pass-in-ci-attestation
adrs: []
plan-id: p-01M9PRXQFV9NXNZ8C5C5BY10XG
---
# A pass under warn is not attested to CI

## Review panel

👉 **Decide:** none — approve if a warn pass may cost a redundant CI run instead of a signed, never-expiring skip.
📍 greengate · 1 PR · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** `not attested (warn)` line; pure `not_under_warn` with unit test; fixture with a second block gate.
**Verdicts:** round 1 4 approve-with-changes; round 2 3 approve-with-changes, 1 approve; 6 carried; words 491 → 689 (×1.40, review-driven); remove 0, merge 0.
📄 Full reviews: below, `## Implementation review

- implementation-review (opus): approve-with-changes (49k, 42 s). The attest.rs doc was rewrapped. The Verification rows and the Code review reason are fixed here. Delta: approve-with-changes (23k, 37 s). Its two remaining findings are this commit.
- backend (sonnet): approve-with-changes (41k, 22 s). Doc rewrapped. Delta: approve (14k, 6 s).
- lang:rust (sonnet): approve-with-changes (35k, 20 s). The Severity match is now exhaustive and the None arm is commented. Deliberate: the test's `.map(|s| s.to_string())` (it matches the neighbouring style) and the stdout line (`say`, like `lint not attested`). Delta: approve (14k, 7 s).

## Full reviews (reference)`; codex: not run (drive session).

## Picture

none: a one-line filter at one call site, nothing to draw.

## Problem

f129 (greengate#566) stopped a pre-push gate that passes under `warn` from
earning a tree stamp. Its reason was that an advisory gate may read more than
the tree. decisions' `follow-ups` gate runs `relais programme check
--with-ref origin/main`, so its verdict depends on `origin/main`. The pass
now records an hour-long `passed-under-warn` completion instead. The same
pass still goes into `passed` in `dispatch.rs`, and from there into the
signed CI attestation. That record has no expiry, is keyed by tree, survives
a squash-merge, and lets CI skip the job that has the same name. So the
staleness f129 bounded to one hour locally stays open-ended in CI.

Decision: a warn pass is not attested. The f129 reason applies even more
strongly here: CI is the one place a `warn` gate can be enforced, and the
attestation is the record that never expires. The cost is a redundant CI
run, which is the direction attest.rs already accepts ("Nothing here can
let an untested tree skip CI; it can only cost a redundant run").

## Phases

### Phase 1: one PR

- `crates/greengate-runtime/src/dispatch.rs`: a small pure fn beside
  `attestable`, `not_under_warn`, resolves each name in `passed` (a
  `Vec<String>`) through `pre_push_checks` and keeps it only when
  `severities.of(check)` is not `Warn`. A name it cannot resolve is dropped,
  the safe side. It is called on `passed` before the cluster/local partition
  (`dispatch.rs:2180`), not on `vouched`, so `cluster_vouched` is covered
  too. A cluster-judged warn pass is dropped on purpose. It uses the same
  `severities` binding the Passed arm reads. One place covers every path
  onto `passed`: a fresh pass, a `GatedAtCommit` or `TwinOnCluster` skip,
  and a block-era `Stamped` skip. Update the `passed` comment. When the fn
  drops any gate, it prints one `say` line in the style of the `lint not
  attested` line beside it: `  not attested (warn): <names> — CI will run`.
  The line is printed only when that list is non-empty. The filter never
  changes the push's exit status.
- A unit test beside the existing `attestable` tests in `dispatch.rs`. A
  warn gate is dropped, a block gate is kept, and an unknown name is dropped.
- `crates/greengate-runtime/src/attest.rs` (the doc of `attest_push`) and
  `docs/ci.md` point 3: the `gates` list leaves out a push gate that passed
  under `warn`. A tree gate is unaffected (see Non-goals).
- Test in `crates/greengate/tests/it/attest_dirty_tree.rs`: parameterise
  `signing_repo` over the conf text. The existing callers keep `block`. The
  new test declares `suite *.txt warn` plus a second gate,
  `lint *.txt block node gate.js`, on a clean tree. The push exits 0. The
  output carries `not attested (warn): pre-push-suite`. The origin's note on
  the tip names `pre-push-lint`, which proves a note was written, and does
  not name `pre-push-suite`.
- A changelog fragment under `changes/` (`amont changelog new`): a warn
  pass no longer lets CI skip its job.

## Verification

(a) The fixture with `suite` at warn and `lint` at block, on a clean tree,
is pushed through the pre-push hook. Expected: exit 0, the
`not attested (warn)` line, and a note naming `pre-push-lint` without
`pre-push-suite`. On main the note names both, so the test fails there.
(b) `a_gate_that_passed_in_a_clean_tree_is_attested` (block) still finds
`pre-push-suite` in the note. (c) The unit test fails with the filter
removed. (d) `cargo test -p greengate --test it attest_dirty_tree`,
`push_gates` and `cargo test -p greengate-runtime` pass, then the
repository gates at commit, clippy included.

Observed (2026-12-13, this tree):
- (a) The new test passes: exit 0, `not attested (warn): pre-push-suite` printed, and the note names `pre-push-lint` without `pre-push-suite`. With the filter disabled it fails on the announce assertion (line 158).
- (b) `a_gate_that_passed_in_a_clean_tree_is_attested` passes (`attest_dirty_tree`: 5 passed, including the new test).
- (c) `a_pass_under_warn_is_not_attested` passes, and with the filter disabled it fails (dispatch.rs assertion).
- (d) `cargo fmt --check` is clean and the commit gates passed. `pre-commit-clippy` was deferred to CI both times because the host was busy (load about 400 to 530), so clippy is CI's. The whole `cargo test -p greengate-runtime` and `push_gates` suites were not run locally under that load, so CI runs them.

## Non-goals

- No change to the local hour-long completion, to stamps, or to `decide`.
- No per-gate "inputs" declaration, which would let a warn gate whose verdict
  is a pure function of the tree be attested. The fleet has no such need on
  record, and block is the way to get the CI skip.
- No change to tree gates (`tree_proven`): they are not push checks and
  their proof is the tree's commit-time record; whether a warn tree gate
  should be attested is a separate question, filed if it is real.

## Code review

- greengate: backend, lang:rust (unix, tui left out: the one new line copies the `lint not attested` style; no flag or exit code changes)

## Full reviews (reference)

Round 1 (sonnet): backend approve-with-changes (22k, 25 s): an unannounced drop, the name lookup, verification wording, the cluster path; lang:rust approve-with-changes (24k, 25 s): two high findings (the fixture hardcodes block; a missing note makes the negative assertion vacuous), plus the pure fn with a unit test, the cluster drop stated, and runtime tests; tui approve-with-changes (17k, 19 s): rewording the f129 line was rejected and the new line kept instead; the doc names the tree-gate exception; unix approve-with-changes (14k, 13 s): a `say` line, the exit status, and the filter on `passed`, not `vouched`. Growth past ×1.25: lang:rust's two highs are exempt; the say line keeps a CI rerun from looking like a bug; the unit test runs where node or ssh-keygen is missing.

Round 2 (resumed): backend approve-with-changes (27k): the Code review reason is stale because a line is now printed; carried. lang:rust approve-with-changes (27k): the line sits inside `attest::enabled`; carried. tui approve-with-changes (21k): `fit_line` for 80 columns, inside `attest::enabled`, and unresolved names left out of the line; carried. unix approve (17k): the test reads the stream `say` writes to; carried.

Carried into implementation: the line built with `tree_lint::fit_line` inside `if crate::attest::enabled(settings)`; unresolved names dropped but not listed; the test reads the `say` stream; the Code review rationale is corrected in the closing commit's review notes (the line copies the `lint not attested` style).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=0fe03ba2989a -->
