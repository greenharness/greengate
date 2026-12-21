---
id: ADR-0030
status: accepted
decisions:
  - key: cli.ship-verb
    choice: "`greengate ship [<pr>] [--wait SECONDS] [--json]` waits for the checks of a pull request, merges it with forge API requests pinned to the judged head sha, reads the pull request back after each one, and fast-forwards the live checkout. It makes at most 3 merge rounds (re-read, merge, read back); a later request follows only a refusal the forge explains as a sibling merge (Forgejo HTTP 409, or 405 \"try again later\" while it re-tests the pull request; GitHub 409, or 405 \"Base branch was modified\") read back as open at the judged head, or a re-read that shows the pull request open at the judged head but not yet mergeable; never an unknown outcome. Rounds are 5 s then 7.5 s apart, jittered, inside the verb's 595 s deadline. It shells out to `gh` for GitHub and `curl` for Forgejo, and never runs `gh pr merge` or enables auto-merge. Exit codes: 0 merged, 1 environment or credential failure, 2 usage, 10 a check is red, 11 pending, blocked or unreadable before the merge request, 12 not mergeable, head moved, foreign merge or rejection (also after the last round, or a signal after a refused request), 13 outcome unknown after the merge request, 130 and 143 for SIGINT and SIGTERM before any merge request. Configuration is git config only: `greengate.ship.forge`, `greengate.ship.forgejo-merge`, `greengate.ship.client-cert`, `greengate.ship.client-key`, and `greengate.ship.mode`, which is reserved and not read"
    replaces: [ADR-0023]
    reason: "A merge that lost a race with a sibling merge left an all-green pull request open until someone ran `ship` again (homelab t162: Forgejo PushRejected, PR 1675). Forgejo also refuses, and reports `mergeable: false`, while it re-tests every pull request whose base just moved. A retry pinned to the judged head and read back each time cannot merge a head the checks did not judge"
---
# 0030 — ship asks again after losing a race with a sibling merge

Documented in [`docs/ship.md`](../docs/ship.md). The plan is
[`docs/plans/2026-12-21-ship-retries-a-lost-merge-race.md`](../docs/plans/2026-12-21-ship-retries-a-lost-merge-race.md).
decided-by: agent (ADR-0080), follow-ups ticket f77.

## Decision

ADR-0023 said the merge is a single request. That rules out `gh pr merge`
and auto-merge, and both stay ruled out. What changes is the count: when two
`ship` runs merge into one base at once, the forge refuses the loser.
Forgejo answers 409 `PushRejected` or `merge push out of date`. While it
re-tests the pull requests on the moved base, it answers 405 "Please try
again later" and its API reads `mergeable: false`. GitHub answers 405 "Base
branch was modified". `ship` now asks again, up to 3 rounds in all.

- Every request stays pinned to the judged head, and every request is read
  back before anything else. A request that merged is reported as merged,
  even when a signal arrives or the deadline runs out right after it.
- A `Raced` refusal is retried only when its read-back shows the pull
  request open at the judged head. A 409 for a real conflict or a moved head
  is ended by that read-back, or by the next re-read.
- An unknown outcome (a timeout, a 5xx) is never retried: it is still read
  back and ends 0, 12 or 13.
- 130 and 143 keep meaning "a signal before any merge request". A signal
  after a refused request ends with that request's verdict, exit 12.

ADR-0023's `dist.binary-name` decision is untouched.

## Retired

The single merge request. Exit 12 `rejected` after a lost race now means
three lost races in a row, and exit 12 `conflicting` at the merge means
three reads that showed the pull request not mergeable.
