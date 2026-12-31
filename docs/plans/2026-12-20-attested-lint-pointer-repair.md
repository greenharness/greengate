---
status: done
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

`DECISIONS` is the absolute path of the `decisions` checkout on the machine
that runs the check (`/Users/fredericrous/Developer/Perso/decisions` when this
was recorded). The second command runs from the greengate root.

- `git -C "$DECISIONS" show origin/main:docs/plans/2026-09-30-attested-whole-tree-lint-signed.md` exits 0.
  It printed the canonical plan, whose front matter begins `status: done`; exit code 0.
- `grep -n '^canonical:' docs/plans/2026-09-30-attested-whole-tree-lint-signed.md` shows the new value.
  It printed `4:canonical: decisions:docs/plans/2026-09-30-attested-whole-tree-lint-signed.md`.

## Phases

- [x] Phase 1 — `docs/plans/2026-09-30-attested-whole-tree-lint-signed.md`
