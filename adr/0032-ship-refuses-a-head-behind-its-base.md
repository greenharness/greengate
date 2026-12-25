---
id: ADR-0032
status: accepted
decisions:
  - key: cli.ship-verb
    choice: "`greengate ship [<pr>] [--wait SECONDS] [--json]` waits for the checks of a pull request, merges it with forge API requests pinned to the judged head sha, reads the pull request back after each one, and fast-forwards the live checkout. It makes at most 3 merge rounds (re-read, merge, read back); a later request follows only a refusal the forge explains as a sibling merge (Forgejo HTTP 409, or 405 \"try again later\" while it re-tests the pull request; GitHub 409, or 405 \"Base branch was modified\") read back as open at the judged head, or a re-read that shows the pull request open at the judged head but not yet mergeable; never an unknown outcome. Before each merge request, while merging is enabled, it asks git in the working directory whether the judged head contains the base's tip (`git fetch -q origin +refs/heads/<base>:refs/remotes/origin/<base>`, tried once more on failure, `refs/pull/<n>/head` fetched when the head is missing, then `git merge-base --is-ancestor origin/<base> <head>`, under one 25 s limit and the repository's own SSH settings); a head behind it is never merged. Rounds are 5 s then 7.5 s apart, jittered, inside the verb's 595 s deadline. It shells out to `gh` for GitHub and `curl` for Forgejo, and never runs `gh pr merge` or enables auto-merge. Exit codes: 0 merged, 1 environment or credential failure, 2 usage, 10 a check is red, 11 pending, blocked or unreadable before the merge request (git giving no answer about the base included; after a refused request that is 12 `rejected`), 12 not mergeable, behind its base (`behind`, with `git rebase origin/<base>`, `greengate land --force` and the re-run as `next:`), head moved, foreign merge or rejection (also after the last round, or a signal after a refused request), 13 outcome unknown after the merge request, 130 and 143 for SIGINT and SIGTERM before any merge request. Configuration is git config only: `greengate.ship.forge`, `greengate.ship.forgejo-merge`, `greengate.ship.client-cert`, `greengate.ship.client-key`, and `greengate.ship.mode`, which is reserved and not read"
    replaces: [ADR-0030]
    reason: "Green checks on a head built on an older base prove nothing about the merged result, and the forge's merge state does not say so. merge-when-green step 1d (decisions f95) asked git before calling `ship`, but `ship` polls and merges by itself, so a base that moved during its poll, or a sibling merge that made the forge refuse a round, still merged an untested result (follow-ups ticket f394)"
---
# 0032 — ship refuses a head behind its base

Replaces greengate's [ADR-0030](0030-ship-retries-a-lost-merge-race.md).
Documented in [`docs/ship.md`](../docs/ship.md), "A head behind its base".
The plan is
[`docs/plans/2026-12-25-ship-refuses-behind-head.md`](../docs/plans/2026-12-25-ship-refuses-behind-head.md).
decided-by: agent (ADR-0080), follow-ups ticket f394.

## Decision

- Before every merge request, `ship` asks git the question step 1d asks:
  does the judged head contain the tip of `origin/<base>`? Strict ancestry,
  as the skill: land's no-overlap acceptance (ADR-0031) is not carried over.
- A head behind its base ends exit 12 `behind`, nothing merged, with the
  rebase, the forced land and the re-run as `next:` lines. The pull request
  is read once more first: merged meanwhile at the judged head ends 0 as
  already merged, and a moved head or a closed pull request ends 12 as such.
- An answer git did not give is never a merge: exit 11 `unreadable` before
  any request, exit 12 `rejected` after a refused one, as a failed re-read
  there already ends.
- A signal during the git calls wins over their answer.
- With Forgejo merging off nothing is merged, so git is not asked.

Every other clause of ADR-0030 holds: the pinned, read-back requests, the 3
rounds, the deadlines and the signals.

## Consequences

- A `Raced` refusal after a sibling merge now usually ends `behind` on the
  next round: the retry merges only a refusal whose base did not move.
- The check narrows the window, it does not close it: the merge request is
  pinned to the head, so a base that moves between the check and the merge
  is not caught. Only the forge's up-to-date branch rule closes it.
- The base check can take 25 s of the 595 s budget, so on Forgejo the
  checks must be green within about 215 s rather than 240 s.
- merge-when-green's step 1d sentence "On the One call it is a pre-check
  only" holds until a greengate release carries this change.
