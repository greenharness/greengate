---
status: active
branch: prog/follow-ups/f299-greengate-plan-unreadable-canonical
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f299-greengate-plan-unreadable-canonical
---
# Repair the attested-lint plan's canonical pointer

## Goal

`docs/plans/2026-09-30-attested-whole-tree-lint-signed.md` names its canonical
plan by a URL on the branch `feat/attested-skip`, which no longer exists, so
the canonical plan cannot be read. Point it at the plan where it lives now,
in the `decisions` repository, in the `<repo>:<path>` form the other plans use.

## Non-goals

- The pointer plan's body and its `repos:` list (f297 owns the `amont` id).

## Code review

- greengate: none — a one-line front-matter edit in a plan.

## Behaviour

`canonical:` becomes `decisions:docs/plans/2026-09-30-attested-whole-tree-lint-signed.md`.

## Verification

- `git -C decisions show origin/main:docs/plans/2026-09-30-attested-whole-tree-lint-signed.md` exits 0.
- `grep -n '^canonical:' docs/plans/2026-09-30-attested-whole-tree-lint-signed.md` shows the new value.

## Phases

- [x] Phase 1 — `docs/plans/2026-09-30-attested-whole-tree-lint-signed.md`
