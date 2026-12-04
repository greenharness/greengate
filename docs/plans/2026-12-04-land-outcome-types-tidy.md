---
status: done
plan-id: p-01M8Z1F39LANDOUTCOMETIDY0001
branch: prog/follow-ups/f39-land-outcome-types-tidy
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f39-land-outcome-types-tidy
---
# f39: tidy land's outcome types

## Goal

Three tidy-ups carried from the review of #611, with no behaviour change.

## Non-goals

Any change to the land JSON, the stderr lines or the exit codes.

## Code review

- greengate: lang:rust

## Phases

1. `crates/greengate-runtime/src/land_outcomes.rs` and `crates/greengate-runtime/src/land.rs`: `Unpassed` becomes a struct (`gate`, `outcome`) with `Unpassed::new`.
2. `crates/greengate-runtime/src/ui.rs`: `printable` writes into one `String` instead of building one per character.
3. `crates/greengate-runtime/src/gate_stamp.rs`: `Note::render` uses `write!` instead of `push_str(&format!(..))`.

## Verification

`cargo test -p greengate-runtime --lib -- land gate_stamp ui::` → all pass (observed, twice). The expected strings are unchanged: the `"unpassed":[...]` JSON in the land tests and the `unpassed_lines` vectors. The only test edits build `Unpassed` values with `Unpassed::new` in place of tuples. `cargo clippy -p greengate-runtime --all-targets -- -D warnings` → clean.

## Review panel

Mechanical, test-backed tidy; no panel beyond the implementation review.

## Implementation review

- implementation-review round 1: approve-with-changes; the three `let _ = write!` got same-line comments and Verification got its evidence (fixed).
- implementation-review delta: approve; both findings resolved; the weak-name candidates ruled fine (closure and comparator scope).
