+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate", "decisions"]
+++
# A test that skips on a missing precondition fails in CI, in Rust and Go

## Question

`ban_terms` refuses `it.skip`, `describe.skip`, `.only`, `fit` and `fdescribe`
in JS and TS. Rust gets only `dbg!`, Python only `breakpoint` and `set_trace`,
and `.go` is not in `EXTS`, so nothing refuses a skipped Rust or Go test.

The fleet skips in two ways greengate cannot see:

- Rust: libtest has no runtime skip, so a test prints and returns, which
  libtest reports as a pass, and `cargo test` hides its output. relais has
  about 35, for example `crates/greenlift-verify/src/verify/stamps.rs:853`
  (`eprintln!("skipped: amont is not installed here …"); return;`). That one
  reads an absent sibling as a pass, against `harness.standalone-tools`.
- Go: `t.Skipf` on a missing dependency. homelab
  `bootstrap/pkg/bootstrap/runner_integration_test.go:106` skips when the
  envtest assets are absent, and nothing in `scripts/ci/go-toolchain.sh`
  installs them, so CI's "Test bootstrap" step likely passes without running
  them (unverified: search a CI log for `skipping envtest-backed test`).

A skip and a pass share an exit code. Agent Substrate hit the same thing (about
280 Postgres tests skipped and green) and fixed it with one named predicate
per repository: skip locally, fail when `CI=true` or an override is set
(their `docs/dev/best-practices/ci-fail-closed.md`).

## Decision (taken when filing, 2026-12-18)

The named-predicate convention, enforced by greengate. Not a plain ban:

- A ban on `t.Skip` or on the Rust idiom also refuses skips that are right,
  like a macOS-only test on Linux (homelab `netboot/port67_test.go:95`), and
  pushes authors to a bare early `return`, which no term check sees.
- Two kinds of skip, two helpers per language:
  - a missing precondition (a tool, Docker, envtest, a cluster): skip
    locally, fail when `CI=true` or `REQUIRE_TEST_DEPS=true`, with a message
    naming the variable;
  - a test that cannot run on this platform: may skip in CI too.
- greengate refuses the raw forms in test code: Go `t.Skip(`, `t.Skipf(`,
  `t.SkipNow(` outside the helper's own file, and the Rust print-and-return
  idiom (`eprintln!("skip…")` followed by `return` in a `#[test]` fn). `.go`
  joins `EXTS`.

## Look at

- `crates/greengate-runtime/src/hooks/ban_terms.rs` (`TERMS`, `EXTS`,
  `focused_suite`, `blank_rust`) and `crates/greengate/tests/it/ban_terms.rs`
  (the ACCEPTED and refused tables).
- Where the helpers live so that each repository can use them without
  depending on greengate (`harness.standalone-tools`): a dev-dependency
  crate and a Go package, or a documented ten-line copy per repository.
- The decisions corpus, for the rule's home (near `ci.attested-skip`).

## Answer looks like

- A decisions ADR that states the convention and the two kinds of skip.
- A merged greengate PR that adds the Go and Rust checks, with table rows for
  the refused raw forms, the helpers, a platform skip and lookalikes in
  strings and comments. It ships in the next release.
- Moving relais, homelab bootstrap and the other repos to the helpers is not
  part of this ticket: file one ticket per repository after the release (the
  pattern of the `relais.toml` line under Out of scope).

## Resolution

gist: `ban-terms` refuses a raw test skip, `t.Skip(`/`t.Skipf(`/`t.SkipNow(` in `_test.go` and a Rust `eprintln!("skip…")` followed by `return`; the convention is decided in decisions ADR-0117 (`code.test-skip-in-ci`).

- Check: `crates/greengate-runtime/src/hooks/ban_terms.rs` (`go_skip`, `rust_skip_return`, `blank_go`; `_test.go` joins `EXTS`); the helper files `skipdeps_test.go` and `test_deps.rs` are exempt. Table rows in `tests/it/ban_terms.rs`.
- Helpers: ten-line copies per language in `docs/test-skips.md` (no dependency on greengate).
- Not seen: a bare early `return` with no message.
- Unreleased, ships with the next greengate release. Then file one ticket per repository (relais, homelab bootstrap, the rest) to move to the helpers.
