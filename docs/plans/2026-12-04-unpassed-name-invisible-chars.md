---
status: done
plan-id: p-01M8Z1F38INVISIBLECHARS0001
branch: prog/follow-ups/f38-unpassed-name-invisible-chars
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f38-unpassed-name-invisible-chars
---
# f38: escape the remaining invisible characters in gate names

## Context

`land.rs`'s `printable` escaped controls and some bidi characters; the unix
review of #611 listed more that hide or reorder text. `hooks/audit.rs` had its
own `printable` that escaped controls only.

## Change

- One `ui::printable`, used by `land.rs` and `hooks/audit.rs`. It escapes
  controls plus U+00AD, U+061C, U+200B–200F, U+2028–202E, U+2060–2064,
  U+2066–206F, U+FEFF and the tag block U+E0000–E007F.
- Names are not quoted in the summary: the integration tests and relais read
  `gate <name> did not pass (<outcome>)` as a contract, and escaping already
  removes the means to forge a line or reorder it.

## Verification

Unit test per range in `ui.rs`; the land unit test covers U+2028 and a tag
character. Seen: `cargo test -p greengate-runtime --lib land`: 27 passed, 0 failed;
the `printable` test passes; `cargo clippy -p greengate-runtime --all-targets
-- -D warnings`: exit 0; the commit's selected integration tests (push_gates,
detached_cluster, audit) passed.

## Review panel

Single-function, test-backed change; no panel beyond the implementation review.
