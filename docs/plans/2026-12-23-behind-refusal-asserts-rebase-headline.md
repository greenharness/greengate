---
status: done
branch: prog/follow-ups/eager-marsh-assert-the-rebase-first-headline-in-the-behind-r
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/eager-marsh-assert-the-rebase-first-headline-in-the-behind-r
plan-id: p-01MAHWNFP77VGWMK2T5HV81Z5F
---
# The behind refusal test asserts the rebase-first headline

## Review panel

👉 **Decide:** none — approve if splitting the helper is the right seam.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet); ⚠ codex: usage limit, not retried.
**Changed by review:** prefix and suffix on one line; a shared `REBASE_FIRST` constant; mutation counts stated.
**Verdicts:** round 1: 2 approve, 2 approve-with-changes; round 2: 4 approve; 0 carried; words 271 → 320 (×1.18).

## Picture

```
  land refuses a behind head                 test helper
  --------------------------                 -----------
  refuse_behind   -"; rebase first"-> assert_behind_refusal (asserts it)
                                            |
  refuse_unjudged -no headline-----> assert_behind_common  (shared facts)
```

The headline used to go unchecked; after this plan a changed message fails
every test whose refusal comes from `refuse_behind`.

## Goal

`greengate land` prints `...; rebase first` when it refuses a head behind its
base, and no integration test notices if that text changes. After this plan
the behind-refusal tests fail when it does.

## Non-goals

- No change to `land`'s output or to any file under `src/`.
- The two `refuse_unjudged` tests keep asserting that the headline is absent.

## Code review
- greengate: backend, lang:rust (unix, tui left out: one test assertion, no output change)

## Behaviour

- `assert_behind_refusal` requires one stderr line that starts with
  `greengate: land: the branch is ` and ends with
  `behind origin/main; rebase first`.
- Two tests (`a_hook_retry_whose_recheck_cannot_fetch_refuses`,
  `a_head_that_moves_after_the_check_is_refused`) go through `refuse_unjudged`,
  which prints no headline on purpose. They call `assert_behind_common`, the
  former body of the helper, and keep their negative check. That check and
  the positive one in `assert_behind_refusal` share one test constant,
  `REBASE_FIRST = "; rebase first"`, so a reworded headline cannot leave
  the negative checks matching nothing.

## Phases

- [x] Phase 1: split the helper in `crates/greengate/tests/it/flows/land.rs`
  and close the ticket in
  `docs/programmes/follow-ups/eager-marsh-assert-the-rebase-first-headline-in-the-behind-r.md`.

## Decision log

- 2026-12-23: the ticket asks for the check inside `assert_behind_refusal`; two
  of its callers must not print the headline, so their shared facts move to
  `assert_behind_common` and `assert_behind_refusal` keeps the ticket's name and
  adds the headline. decided-by: agent (ADR-0080).

## Verification

- Baseline: `cargo test -p greengate --test it flows::land` → all pass.
  Observed: 20 passed, 0 failed.
- Change `; rebase first` in `crates/greengate-runtime/src/land.rs` to
  `; rebase now`, rerun → exactly 12 `flows::land` tests (those calling
  `assert_behind_refusal`) fail on the headline assertion, and
  `a_hook_retry_whose_recheck_cannot_fetch_refuses` and
  `a_head_that_moves_after_the_check_is_refused` pass; restore.
  Observed: 8 passed, 12 failed, each panicking at the headline assertion
  (`flows/land.rs:528`); both named tests passed; `land.rs` restored.
- `cargo clippy -p greengate --all-targets -- -D warnings` → observed: pass.

## Implementation review

- implementation-review: approve-with-changes; plan record and baseline label, both fixed; 83k, 38 s.
- backend: approve; no findings; 46k, 17 s.
- lang:rust: approve; no findings; 36k, 8 s.

## Outcome

The behind-refusal tests now require the rebase-first headline. Nothing under
`src/` changed.

## Full reviews (reference)

- backend (sonnet): round 1 approve, 1 low (mutation counts), 38k, 39 s; round 2 approve, 22k, 32 s.
- lang:rust (sonnet): round 1 approve-with-changes, 1 low (vacuous negatives), 32k, 35 s; round 2 approve, 33k, 33 s.
- tui (sonnet): round 1 approve-with-changes, 1 low (same as lang:rust), 31k, 28 s; round 2 approve, 27k, 14 s.
- unix (sonnet): round 1 approve, 1 low (suffix-only check), 22k, 27 s; round 2 approve, 28k, 26 s.
- codex: exit 1, usage limit until 2026-12-26.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=1c257de9a2da -->
