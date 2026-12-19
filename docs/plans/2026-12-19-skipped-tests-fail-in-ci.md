---
status: approved
branch: prog/follow-ups/f69-skipped-tests-fail-in-ci-rust-go
repos: [greengate, decisions]
ticket: greengate:follow-ups/f69-skipped-tests-fail-in-ci-rust-go
---
# ban-terms refuses a raw test skip in Go and Rust

## Goal

A skip and a pass share an exit code, so a test that skips on a missing
precondition passes in CI without running. The convention (decided when the
ticket was filed, 2026-12-18): a missing precondition skips locally and fails
when `CI=true` or `REQUIRE_TEST_DEPS=true`; a platform skip may skip in CI too.
greengate refuses the raw forms so authors reach for the named helpers.

## Steps

1. `ban_terms.rs`: `locate` gets the original text beside the blanked one.
   New terms: Go `t.Skip(`, `t.Skipf(`, `t.SkipNow(` (receiver `t`, `b`, `f`,
   `tb` or `.T()`) in `_test.go` files, with a Go blanker (line and block
   comments, interpreted and raw strings, runes); Rust `eprintln!`/`println!`
   of a string starting `skip` followed by `return` in the same block.
   `_test.go` joins `EXTS`. The helpers' own files (`skipdeps_test.go`,
   `test_deps.rs`) are exempt.
2. Table rows in `tests/it/ban_terms.rs`: refused raw forms, the helper calls
   and a platform skip helper, lookalikes in strings and comments.
3. `docs/test-skips.md`: the two kinds of skip and a ten-line helper per
   language for each repository to copy (`harness.standalone-tools`: no
   dependency on greengate); `docs/checks.md` row updated.
4. Decisions ADR (separate PR in `decisions`) states the convention.
5. Moving relais, homelab and the rest to the helpers is out of scope: one
   ticket per repository after the release.

## Code review

lang:rust
