---
status: active
branch: prog/follow-ups/f301-greengate-holder-repo-while-held-untested
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f301-greengate-holder-repo-while-held-untested
---
# The held slot's holder repo is tested

## Goal

While a rehearsal holds its slot, `greengate slots --json` reports the holder
`repo` as the source worktree's canonical path; a regression there fails the suite.

## Non-goals

- Any change to `holder_for`, `Holder::here` or `canonical_repo`.

## Code review

- greengate: none — a test-only change to one existing integration test.

## Behaviour

Test only. In `a_rehearsal_journals_the_source_worktrees_canonical_path` the
gate script itself runs `greengate slots --json` (so the slot is held) and writes
it to a file; the test asserts `"held":1`, the canonical path, and no symlink path.

## Verification

- On this branch, `cargo test -p greengate --test it a_rehearsal_journals` → 1 passed; the held view carries `"held":1` and `"repo":"<canonical path of the source worktree>"`, and not the symlink path.
- Mutation: with `holder_for` not applying the source worktree, the test fails
  ("want … in the held view", holder repo = the snapshot path); restored after.

## Phases

- [x] Phase 1 — `crates/greengate/tests/it/rehearsal.rs`
