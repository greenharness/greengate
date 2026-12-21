---
status: active
branch: prog/follow-ups/f348-greengate-tests-hardcode-check-count
repos: [greengate]
adrs: [ADR-0022, ADR-0024]
ticket: decisions:follow-ups/f348-greengate-tests-hardcode-check-count
---
# Tests derive the check count from the registry

## Goal

Adding a built-in check fails no test that merely counts. Five asserts held a
literal: `registry.rs` (`CHECKS.len() == 40`), fleet `checks.rs` (two 40s),
`dispatchers.rs` ("28 checks skipped") and fleet `tui.rs` ("28 checks").

## Phase 1

- Drop the redundant `CHECKS.len() == 40` (the next assert already ties the
  stage counts to `CHECKS.len()`).
- Fleet `checks.rs`: compare to `registry::CHECKS.len()`.
- `dispatchers.rs` and `tui.rs`: build the expected text from
  `registry::stage_checks(Stage::PreCommit).count()`.

Verification: `cargo test -p greengate-fleet --bins`, the dispatchers test.
