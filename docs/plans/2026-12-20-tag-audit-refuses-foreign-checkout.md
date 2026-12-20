---
status: active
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

- [ ] Phase 1 — `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/tag-audit-refuses-foreign-checkout.md`
