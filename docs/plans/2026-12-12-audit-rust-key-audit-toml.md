---
status: active
branch: prog/follow-ups/f57-audit-rust-key-misses-audit-toml
repos: [greengate]
ticket: greengate:follow-ups/f57-audit-rust-key-misses-audit-toml
---
# audit-rust's record key includes `.cargo/audit.toml`

## Problem

The `pre-push-audit-rust` record (git notes, 24 h) is keyed on the commit's
`Cargo.lock` blob alone. `cargo audit` also reads `.cargo/audit.toml`
(ignores), so editing it leaves the key unchanged and a land within a day
replays the old verdict (relais PR #803 printed a stale chrono warning).

## Change

One phase, one PR. In `crates/greengate-runtime/src/hooks/audit.rs`:

- `inputs_of("pre-push-audit-rust")` becomes `["Cargo.lock", "audit.toml"]`;
  files are matched by base name, so a nested `.cargo/audit.toml` counts.
- The branch-key line building moves into a pure `branch_inputs(names,
  listing)` so it is unit-testable without a repository.
- Unit test: changing the `.cargo/audit.toml` blob changes the rust key; an
  unrelated file does not; other audits do not read it.

Release records are keyed by the whole tree already; no change there.
Repositories with no `audit.toml` keep their key text, so no cached record is
lost. No release beyond the next regular one.

## Verification

`cargo test -p greengate-runtime audit_toml`, `cargo fmt --check`, clippy.
