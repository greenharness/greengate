---
status: approved
branch: prog/bounded-waits/t16-ship-no-pr-exits-three
repos: [greengate]
ticket: decisions:bounded-waits/t16-ship-no-pr-exits-three
---
# greengate ship: no pull request for the branch exits 3

## Goal

Programme goal G3: one wait contract is decided and every wait verb keeps it.
ADR-0114 (`harness.wait-contract`) gives exit 3 to an unknown target.
Rule: `cli.compat.interface-is-public` (an exit changes, so the exit list is
updated in step).

## Decision

A branch with no pull request is an unknown target, like a pull request number
that does not exist: exit 3, status `unknown`. It is the same question ("is
there such a pull request?") answered the same way, and a caller that handles 3
for `ship <n>` handles it here. A failure to ask (gh or curl failing for any
other reason, a detached HEAD, an unreadable list) stays exit 1.

## Steps

1. `resolve_pr` returns a typed error: `NoPullRequest` (gh says "no pull
   requests found", or the Forgejo list was read and holds none for the
   branch) or `Failed`. The caller maps the first to `EXIT_NOT_FOUND`.
2. Tests: the branch-has-none cases exit 3; a failed gh/curl and a detached
   HEAD stay 1.
3. `docs/ship.md` exit table: row 1 loses "no pull request found"; row 3 reads
   "The pull request does not exist (named by number, or none for the current
   branch)". `--help` text kept in step if it lists exits.
