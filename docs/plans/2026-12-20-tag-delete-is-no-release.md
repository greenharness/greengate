---
status: active
branch: prog/follow-ups/f285-greengate-tag-delete-reads-working-tree-waivers
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f285-greengate-tag-delete-reads-working-tree-waivers
---
# A tag delete is no release

## Goal

A push that only deletes a `v*` tag publishes nothing, so it is no release: no
release refusal and no release judgement, whatever the working tree holds.

## Non-goals

- Pushes that create a `v*` tag; waiver syntax, expiry, the tagged-commit read (f41).

## Code review

- greengate: none beyond implementation-review. Reason: a 7-line `releasing` guard plus tests; backend and lang:rust profile reviewers read this exact diff from their briefs (files, not pasted into the prompt, so the push hook cannot recognise them) and reported only low findings, left unfixed and filed as leftovers.

## Behaviour

Decision: a delete is no release (it ships nothing, and `releasing`'s own doc
already said "deletes push no code"). In `hooks/audit.rs`, `releasing` ignores a
ref whose local oid is null. A delete-only push is then `AuditMode::Branch`:
findings warn and nothing is refused (a branch run may still read the working-tree waiver file to say a finding is covered, as for any branch push; no release judgement rests on it). A mixed push (delete plus a real
`v*` tag) still gates on the tag. `release_commits`'s own delete filter stays.

## Verification

- Unit `a_tag_delete_is_no_release`; integration
  `a_tag_delete_passes_whatever_the_working_tree_holds` (no file, a void waiver,
  a malformed file: exit 0, no release refusal; creating the tag still refuses).
- `cargo test -p greengate audit` and the crate's unit tests.

## Phases

- [x] Phase 1 — `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/tag-delete-is-no-release.md`

## Decision log

- 2026-12-20 — chosen: a delete is no release, not a documented working-tree read; decided-by: agent (ADR-0080).
