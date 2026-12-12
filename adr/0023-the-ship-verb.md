---
id: ADR-0023
status: accepted
decisions:
  - key: cli.ship-verb
    choice: "`greengate ship [<pr>] [--wait SECONDS] [--json]` waits for the checks of a pull request, merges it with one forge API request pinned to the judged head sha, reads the pull request back, and fast-forwards the live checkout. It shells out to `gh` for GitHub and `curl` for Forgejo, and never runs `gh pr merge` or enables auto-merge. Exit codes: 0 merged, 1 environment or credential failure, 2 usage, 10 a check is red, 11 pending, blocked or unreadable before the merge request, 12 not mergeable, head moved, foreign merge or rejection, 13 outcome unknown after the merge request, 130 and 143 for SIGINT and SIGTERM before the merge request. Configuration is git config only: `greengate.ship.forge`, `greengate.ship.forgejo-merge`, `greengate.ship.client-cert`, `greengate.ship.client-key`, and `greengate.ship.mode`, which is reserved and not read"
    first: true
    reason: A pull request is merged by hand after a wait that an agent cannot bound or report; one verb gives a pinned merge and a distinct exit code for each way it can end
  - key: dist.binary-name
    choice: greengate
    replaces: [ADR-0001]
    reason: The binary has been `greengate` since the rename; the amont name remains only in historical records
---
# 0023 — the ship verb, and the binary called greengate

Documented in [`docs/ship.md`](../docs/ship.md).

## Decision

`ship` is a new verb. It shells out to `gh` and `curl` instead of linking a
forge library, so the dependency budget of ADR-0001 holds, and every child
runs under a bounded deadline. Its exit codes are public interface: 0, 1, 2,
10, 11, 12, 13, 130 and 143. Its settings are git config keys under
`greengate.ship.`, in line with ADR-0001's rule that git config is the one
source; `mode` is reserved for a later bot mode.

The merge is a single request pinned to the head sha the checks were judged
on, so a moved head is refused by the forge. `ship` never calls
`gh pr merge` and never enables auto-merge.

ADR-0001's `dist.binary-name` (`amont`) is replaced: the binary is
`greengate`. The rest of ADR-0001, one binary with the hook name in argv[1],
git config as the only source, the dependency budget and Windows parity,
stands.
