+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
+++
# `run --stamp <short name>` misses a skipped commit-time twin

## Question

From the decisions ADR-0100 plan (inbox, 2026-12-10): a repository that writes
`skip cargo-test` and keeps a `pre-commit cargo-test` declaration cannot stamp
by the short name. `greengate run --stamp cargo-test` exits 4 on a docs-only
tree. The reason is that `twin_of` and `token_for` read
`blocking_commit_decls`, and that function leaves out skipped declarations.
Should a skipped commit-time declaration still pair with its push twin, so
that `run --stamp cargo-test` stamps it?

## Look at

- `crates/greengate-runtime/src/run_stamp.rs`: `token_for` and `twin_of`.
- `crates/greengate-runtime/src/hooks/run_tests.rs`: `blocking_commit_decls`,
  which leaves out skipped declarations.
- The workaround: the `relais.toml` files of greenbelay, relais and greengate
  name `pre-commit-cargo-test` instead of `cargo-test` (see greenbelay's
  `relais.toml` and `greengate.conf` comments).

## Answer looks like

A test in which `skip cargo-test` plus a `pre-commit cargo-test` declaration
makes `run --stamp cargo-test` exit 0 on a docs-only tree. Once a release
carries the fix, file one ticket per repository to move its `relais.toml`
back to `cargo-test`. If short names should not reach skipped declarations,
the Resolution says why, and the workaround stays.
