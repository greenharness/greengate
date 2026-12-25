---
id: ADR-0026
status: accepted
decisions:
  - key: cli.ship-wait-contract
    choice: "`greengate ship [<pr>] --wait SECONDS` keeps the wait contract of decisions ADR-0114. `--wait` defaults to 540 and is refused above 570 (exit 2); 0 reads once. Exit codes: 0 merged, 10 a check is red, 11 blocked or unreadable before the merge request (needs review, a check that cannot be judged, or 5 failed reads in a row after a good one), 12 not mergeable, 13 outcome unknown after the merge request, 75 checks still pending at the cap (the last stderr line is `rerun: greengate ship <pr>`, with `--wait N` when it is not the default), 1 environment (also 5 failed reads when none succeeded), 3 the pull request does not exist (GitHub \"Could not resolve to a PullRequest\" or an HTTP 404), 2 usage, 130 and 143 for SIGINT and SIGTERM (also with the `rerun:` line). Polling starts at 5 s, grows by 1.5 to 30 s, each interval jittered by 20 %. `--json` prints verb, target, state, exit, elapsed_s, cap_s, polls, detail and rerun; the former keys status, pr, sha, checks and live stay beside them for one release"
    first: true
    reason: ship ended pending with 11, which an agent reads as a failure, and waited an hour by default, which the Bash tool kills at ten minutes; the shared contract moves pending to 75 and the cap to 540
---
# 0026 — ship keeps the wait contract

Applies decisions ADR-0114 to `greengate ship`, as its ticket t10 of the
programme bounded-waits. Documented in [`docs/ship.md`](../docs/ship.md).

## Decision

Exit codes are public interface, so the change is stated here before the code.
Two meanings change: 11 was "pending or blocked", it is now blocked or
unreadable only, and pending is 75; the default cap goes from 3600 to 540.
A caller that re-runs on 11 would loop on a pull request that needs review, so
the merge-when-green skill moves in the same release. The merge itself, the
12 and 13 subtypes of blocked, and the signal handling are unchanged.

## Retired

The `next: greengate ship --wait <seconds>` placeholder line.
