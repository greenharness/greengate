---
id: ADR-0025
status: accepted
decisions:
  - key: cli.ci-wait-verb
    choice: "`greengate ci wait (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]` waits for a CI run or the checks of a commit on GitHub or Forgejo, under the wait contract of decisions ADR-0114. `--wait` defaults to 540 and is refused above 570; 0 reads once. Exit codes: 0 every check passed, 10 a check or run is red (the failing job or check is printed as `failed: <name>`), 11 blocked or unreadable evidence, 75 still pending at the cap (the last stderr line is `rerun: <exact command>`), 3 the pull request, commit or run does not exist, 1 environment or credential failure, 2 usage, 130 and 143 for SIGINT and SIGTERM. It shells out to `gh` for GitHub and `curl` for Forgejo, reads and never merges, and shares `ship`'s settings (`greengate.ship.forge`, `greengate.ship.client-cert`, `greengate.ship.client-key`)"
    first: true
    reason: An agent waiting on a CI run wrote its own sleep loop that the Bash tool killed at ten minutes; one bounded verb gives a distinct exit for ok, bad and still pending, and names the failing job so the next step needs no search
---
# 0025 — the ci wait verb

Documented in [`docs/ci-wait.md`](../docs/ci-wait.md).

## Decision

`ci wait` is a new verb, separate from `ship --wait`, which is bound to a merge
(ADR-0023). Its exit codes are public interface. It reuses `ship`'s forge
reading, so it judges a commit by the same checks the merge gate judges, and it
adds the one thing a bare read lacks: a name for what failed.

On Forgejo 15 there is no per-run jobs API; the failing name comes from the
commit statuses of the run's head sha.

It decides nothing about what to do after the wait: the agent reads the log.

- cli.ship-verb

## Retired

None.
