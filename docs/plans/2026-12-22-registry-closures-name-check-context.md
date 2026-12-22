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
