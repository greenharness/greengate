---
status: done
branch: prog/follow-ups/f452-greengate-declared-journey-flakes-on-macos
repos: [greengate]
ticket: decisions:follow-ups/f452-greengate-declared-journey-flakes-on-macos
plan-id: p-01MB5TNH205JW5KT4MC39MME5N
---
# The declared journey waits for the background warm

## Review panel

👉 **Decide:** none — approve if a retrying test helper plus a forced-race test is the right fix.
📍 greengate · 2 phases · 1 merge candidate · 335 words · next: Phase 1. Panel: backend (sonnet-5-6).
**Changed by review:** Cause wording fixed; Phase 2 forced-race test and a Verification section added.
**Verdicts:** 1 approve-with-changes; 1 carried; words 206 → 335 (×1.63).

## Goal

`flows::declared::the_declared_journey` stops failing at step `tree, lockfile`
on a slow host. It failed once (greengate#784, 2026-12-20, macos-latest, passed
on rerun) in about 70 hooked commits that had never failed before.

## Cause

The failure is `after != before` at `crates/greengate/tests/it/flows/declared.rs:1116`: the namespace was the
old one after `warm(r)`. The `chore: upgrade` commit finds the gate cold and
starts `amont warm --worker` in the background, which takes the gate's lock.
The test's foreground `amont warm` then meets the lock, prints "another run
holds the cache — skipped" and exits 0 (the `try_lock` arm in `crates/greengate-runtime/src/tree_lint.rs`), so
the namespaces are read before the worker has entered the new one. The
failing order: the worker takes the lock first and has not yet replaced the
namespace (`try_lock`, then `enter_namespace`) when the test reads it; a loaded
host can stall the worker there.

## Phases

- [x] Phase 1 — `warm` in `crates/greengate/tests/it/tree_gates.rs` repeats
  `amont warm` while its output holds "another run holds the cache", 200 ms
  apart, up to 120 s, then fails with the output. No product code changes: the
  skip is the designed behaviour of a commit-time warm.
- [x] Phase 2 — a test in `crates/greengate/tests/it/tree_gates.rs` makes the
  race certain: a gate whose script writes a marker file, then waits (60 s
  bound) for a `release` file; a child `amont warm` spawned on it; a wait for
  the marker (the lock is then held); then `warm_with`, whose `on_skip` writes
  `release` after each skip. It asserts at least one skip, a completed
  namespace right after the foreground warm returns, output holding
  `: already warm` or `: warm (`, and that the child exits 0. It fails without
  the loop, and fails if the product rewords the skip line.

## Verification

Phase 2's test is the forced race: run it with the loop removed (it fails) and
restored (it passes), and record both in the PR. Then `flows::declared` and the
`tree` tests.

## Non-goals

No change to the product's warm or lock.

## Code review
- greengate: backend, lang:rust, unix, tui (no output change; run for the gate)

## Verification results

- Phase 2's test with the retry forced off (`if true ||`): failed (the first attempt returned at the skip). Restored: passed (6.6 s). The gate waits for an observed skip, so the contention does not depend on host speed.
- `flows::declared` (1 test, 152 s) and the `tree` tests (76 s): passed.

## Implementation review

implementation-review: approve-with-changes, 2 low (ticks; accept the `: warm (` line), applied. code-review lang:rust: approve, 1 low (worker `try_wait` in the wait loop), applied.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=a40a70478d56 -->
