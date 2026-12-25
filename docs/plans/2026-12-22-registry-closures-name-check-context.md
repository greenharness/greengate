---
status: active
branch: prog/follow-ups/f349-greengate-registry-ctx-closure-name
repos: [greengate]
adrs: [ADR-0011]
ticket: decisions:follow-ups/f349-greengate-registry-ctx-closure-name
---
# Registry closures name their parameter check_context

## Goal

`names.reveal-intent` lists `ctx` as an abbreviation that is not a domain word.
Every closure in `crates/greengate-runtime/src/registry.rs` takes `|ctx|`.

## Phase 1

- Rename the closure parameter `ctx` to `check_context` in `registry.rs`, all
  occurrences together; run `cargo fmt`.
- The `Ctx` type is untouched: this is a closure-parameter rename only.
- Verify: `cargo test -p greengate-runtime`.
- Result: `cargo test -p greengate-runtime` passed (452.9s run, 2026-12-22);
  `cargo fmt` applied; the pre-commit clippy gate passed.
- Out of scope: `ctx: &Ctx` parameters in `check.rs`, `dispatch.rs`,
  `manifest.rs` and `run_stamp.rs` are function parameters, not registry
  closures; the ticket names only the registry's closures.
