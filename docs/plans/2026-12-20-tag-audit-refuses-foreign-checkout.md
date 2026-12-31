---
status: done
branch: prog/follow-ups/f284-greengate-tag-audit-lockfile-from-checkout
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f284-greengate-tag-audit-lockfile-from-checkout
---
# A v* tag audit refuses a checkout that is not the tagged commit

## Goal

The `v*` audit takes its findings from the lockfile in the checkout it runs
in, and (since #691) its waivers from the tagged commit. A push from a
checkout at another commit pairs one commit's findings with another's
waivers. The audit must judge one commit.

## Non-goals

- Branch pushes, waiver syntax and expiry; unchanged.
- Auditing a snapshot of the tagged commit (the tools read the working tree).

## Behaviour

Decided-by: agent (ADR-0080), the ticket's second option: when a release push
resolves tagged commits and any is not `HEAD`, the audit fails before running
a tool, naming the commits and saying to check out the tag (or a detached
worktree at it). An unresolvable oid (rehearsal snapshot) still falls back as
before. Chosen over `git show` of the lockfile because every audit tool reads
the working tree (cargo, pnpm, uv, venv), so a per-commit lockfile read would
need a materialised snapshot per tool.

## Verification

- New test: a checkout at another commit is refused for a tag whose commit is clean; a checkout at the tag passes. Fails without the change.
- Existing `audit::` tests adjusted where they pushed a tag from another checkout.

## Phases

- [x] Phase 1 — `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `crates/greengate/tests/it/push_gates.rs`, `changes/tag-audit-refuses-foreign-checkout.md`

## Result

New test `a_tag_is_refused_from_a_checkout_at_another_commit` passes; without `foreign_checkout` its first push exits 0 and the assertion fails. `a_tag_is_judged_on_the_tagged_commits_waiver_file` was adjusted: it now checks out the tagged commit before each push, and tags at two different commits are refused (the intersection in `load_all` only matters for tags at one commit). An unresolvable tag beside a resolvable one is skipped by the comparison. In `push_gates.rs`, `land_tag_lands_a_clean_tag_and_refuses_one_already_on_the_remote` now asserts that a push from a checkout past the tag is refused, then checks out the tagged commit before the landing push.
