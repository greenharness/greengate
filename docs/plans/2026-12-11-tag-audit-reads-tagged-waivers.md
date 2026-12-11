---
status: active
branch: prog/follow-ups/f41-greengate-tag-audit-reads-working-tree
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f41-greengate-tag-audit-reads-working-tree
plan-id: p-01M9KCEFGHFWQBJQGF3Q5X6W9G
---
# The tag audit reads the waiver from the tagged commit

## Review panel

👉 **Decide:** none — approve if the tagged commit, not the checkout, should judge a release's waivers.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** fallback only when no commit resolves; several tag refs intersect; refusal names its source.
**Verdicts:** 4 approve-with-changes; round 2 no blocker; extra tests (annotated tag, two-tag push, subdirectory, zero-oid delete) carried.

## Picture

```
land --tag v1 --rehearsal: snapshot of tag commit --> waiver honoured
push-time audit:           working tree (may lack it) --> refused   (today)
push-time audit:           git show <tag commit>:.greengate-audit-waivers  (after)
```

The picture shows the rehearsal and the push reading the waiver from two places today, and from one after.

## Goal

A `v*` tag landed from any clean worktree is judged on the tagged commit's own
`.greengate-audit-waivers`, as the rehearsal judges it (customer-vision v0.4.1
landed only from a detached worktree at the tag).

## Non-goals

- Branch pushes never consult waivers; unchanged.
- Waiver syntax, expiry and the 90-day cap; unchanged.

## Code review

- greengate: backend, lang:rust

## Behaviour

In `hooks/audit.rs`, a release push resolves the commit its `v*` tag ref
points at (`<local oid>^{commit}`, so an annotated tag is peeled) and loads
the waiver file (new name, else the old one) with `git show <commit>:<file>`.
Only when no release ref's commit resolves (`rev-parse --verify <oid>^{commit}`
fails: a rehearsal snapshot, or a synthetic oid) is the working tree read as
before. Once a commit resolves, a file absent from it waives nothing, even when
the working tree holds one, and a read that fails after the file is known to
exist waives nothing too; neither falls back. A push with several `v*` refs
covers an id only when every tagged commit's file waives it. A refusal names
the source: the short commit ids, or the working tree, and says to commit the
file and re-tag. The branch-run warning says a tag passes only when the tagged
commit contains the waiver file.

## Verification

- New test `a_tag_is_judged_on_the_tagged_commits_waiver_file`: a checkout lacking the waiver still passes a tag whose commit has it; a checkout holding it does not excuse a tag whose commit lacks it.
- The existing 57 `audit::` tests pass (they use an unresolvable oid, the fallback).

## Phases

- [ ] Phase 1 — `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/tag-audit-tagged-waivers.md`

## Decision log

- 2026-12-11 — chosen: read from the tagged commit with a working-tree fallback, not require a resolvable commit: the rehearsal snapshot has none.

## Full reviews (reference)

Round 1: backend, rust, tui, unix all approve-with-changes. Round 2: no new blocker; the mixed resolved/unresolved ref gap was fixed in code (null object waives nothing). Test additions beyond the two directions and the refusal text are carried into implementation.

<!-- panel: repos=greengate reviewers=backend,language,tui,unix body-sha=bd4da3e02571 -->
