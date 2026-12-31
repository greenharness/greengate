---
status: active
branch: prog/follow-ups/f287-greengate-mixed-push-null-oid-refusal
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f287-greengate-mixed-push-null-oid-refusal
---
# A mixed-push refusal names only commits that exist

## Goal

When a push carries a `v*` tag whose object is not in this repository beside
one that is, the refusal text names only the real commits, never the 40-zero
placeholder `release_commits` uses for the unresolved tag.

## Non-goals

- The `release_commits` placeholder itself (it keeps the intersection of waivers empty); `foreign_checkout` (already skips it).

## Code review

- greengate: none — a one-line filter in `waiver_source` plus a unit test.

## Behaviour

`waiver_source` in `hooks/audit.rs` lists `tagged` commits for the refusal and
prints the null placeholder. It filters the placeholder as `foreign_checkout`
does; when only placeholders remain it reads as the working-tree line.

## Verification

- Unit `waiver_source_skips_the_null_placeholder`: fails while the placeholder prints.
- `cargo test -p greengate-runtime audit`.

Observed 2026-12-31, on the code of greengate main `ae11b1446` (recorded after the merge):

- With the placeholder filter removed from `waiver_source`, `waiver_source_skips_the_null_placeholder` fails; a mixed push then prints `waivers read from tag commit 0000000000, …`.
- With the filter in place, `cargo test -p greengate-runtime audit`: 61 passed, 0 failed.

## Phases

- [x] Phase 1 — `crates/greengate-runtime/src/hooks/audit.rs`, `changes/mixed-push-refusal-skips-null-oid.md`

## Decision log

- 2026-12-20 — chosen: skip the placeholder in the text, keep it in the data; decided-by: agent (ADR-0080).
