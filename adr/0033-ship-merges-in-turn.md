---
id: ADR-0033
status: accepted
decisions:
  - key: cli.ship-verb
    choice: "`greengate ship [<pr>] [--wait SECONDS] [--json]` waits for the checks of a pull request, merges it with forge API requests pinned to the judged head sha, reads the pull request back after each one, and fast-forwards the live checkout. It makes at most 3 merge rounds (re-read, merge, read back); a later request follows only a refusal the forge explains as a sibling merge (Forgejo HTTP 409, or 405 \"try again later\" while it re-tests the pull request; GitHub 409, or 405 \"Base branch was modified\") read back as open at the judged head, or a re-read that shows the pull request open at the judged head but not yet mergeable; never an unknown outcome. Once the checks are green, and while merging is enabled, it takes its turn in the base's merge line when there is one: `refs/merge-turn/<base>` exists on `origin` and `merge_turn.py` is installed (`greengate.ship.merge-turn`, a path or `off`; by default the merge-when-green skill's own). It calls that script (`take --wait 0` every 30 s, then `leave`) and never reads or writes the ref's content; a line it cannot read after 3 tries is passed over and the merge goes on as without one. It leaves the line on every end but 75 and `behind` from the worktree that has the judged head checked out. Before each merge request, while merging is enabled, it asks git in the working directory whether the judged head contains the base's tip (`git fetch -q origin +refs/heads/<base>:refs/remotes/origin/<base>`, tried once more on failure, `refs/pull/<n>/head` fetched when the head is missing, then `git merge-base --is-ancestor origin/<base> <head>`, under one 25 s limit and the repository's own SSH settings); a head behind it is never merged. Rounds are 5 s then 7.5 s apart, jittered, inside the verb's 595 s deadline. It shells out to `gh` for GitHub and `curl` for Forgejo, and never runs `gh pr merge` or enables auto-merge. Exit codes: 0 merged, 1 environment or credential failure, 2 usage, 10 a check is red, 11 blocked or unreadable before the merge request (another worktree holding the pull request's place in the line, or git giving no answer about the base included; after a refused request that is 12 `rejected`), 75 checks still pending, or another pull request holding the turn, at the cap, 12 not mergeable, behind its base (`behind`, with `git rebase origin/<base>`, `greengate land --force` and the re-run as `next:`), head or base moved, foreign merge or rejection (also after the last round, or a signal after a refused request), 13 outcome unknown after the merge request, 130 and 143 for SIGINT and SIGTERM before any merge request. Configuration is git config only: `greengate.ship.forge`, `greengate.ship.forgejo-merge`, `greengate.ship.client-cert`, `greengate.ship.client-key`, `greengate.ship.merge-turn`, and `greengate.ship.mode`, which is reserved and not read"
    replaces: [ADR-0032]
    reason: "Green pull requests of one base merge one at a time since skills v0.41.0, in the order kept in `refs/merge-turn/<base>`. `ship` merged without a place, so each `ship` cost the pull request holding the turn one more CI round (homelab, 2026-12-28: #2650 merged past #2525 and the three behind it)"
---
# 0033 — ship merges in turn

Replaces greengate's [ADR-0032](0032-ship-refuses-a-head-behind-its-base.md).
Documented in [`docs/ship.md`](../docs/ship.md), "The merge line". The plan is
[`docs/plans/2026-12-28-ship-takes-a-merge-turn.md`](../docs/plans/2026-12-28-ship-takes-a-merge-turn.md).
decided-by: agent (ADR-0080), follow-ups ticket molten-orchid.

## Decision

- `ship` takes a place itself and waits, rather than reading the line and
  exiting with its own code. Such a code would leave every caller to write
  take, renew and leave around `ship`, and until each did, its pull request
  would be refused without ever getting a place. Waiting fits the exit it
  already has: 75, with a `rerun:` line.
- The line's format keeps one owner, `merge_turn.py` of the merge-when-green
  skill. `ship` acts on the script's exit code and asks git only whether the
  ref exists.
- The line saves CI rounds, it does not guard the merge: a repository with no
  line, a host with no script and a line that cannot be read merge as before.
  A line this run has already waited in is not passed over: it ends at 75.
- A place is given up on every end except the two that come back for it: 75,
  and `behind` from the worktree that will do the rebase.

Every other clause of ADR-0032 holds, the base check before each merge request
first of all.

## Consequences

- On a base with a line, a green pull request can take several calls of `ship`
  to merge. A caller must run it again on 75, as for pending checks.
- `ship` does not renew its place while it polls checks. After `behind`, a
  rebase and CI round longer than 30 minutes loses the place.
- A host without the skill still merges past the line.
