# Full reviews: Say what a mode does, once and correctly

All panel seats ran on sonnet; Codex ran at high effort.

## Round 1

- **backend** approve-with-changes (19k, 21 s). 1 medium, accepted: a land
  that owes gates was unverified (measured: two lines, rehearsal and hook).
  2 medium, rejected: `<observed>` rows are filled at F3, before the push.
  3 low, accepted: the base-fetch wording names no cause and adds no retry.
  4 low, accepted: the second PR to merge rebases and re-runs the checks.
  5 low, accepted: the ticket-vision AGENTS.md follow-up goes to its inbox.
- **lang:rust** approve-with-changes (23k, 24 s). 1 medium, accepted: the
  owed-gate land case. 2 medium, rejected: an enum instead of the `announce`
  bool, because `select` is private and `selected_during` and
  `selected_quietly` are its only entry points. 3 medium, accepted: the
  test runs both blocks under `set -euo pipefail`. 4 low, accepted: the
  `--check` uses the worktree's binary. 5 low, accepted: rebase and the next
  version.
- **platform** approve-with-changes (22k, 22 s). 1 medium, accepted: the
  markers are named exactly. 2 medium, accepted: the overlap with t15.
  3 low, accepted: git's error stays on the log. 4 low, accepted: the
  workflows already rendered in the pilots are a non-goal.
- **unix** approve-with-changes (19k, 20 s). 1 medium, accepted: drop
  `2>/dev/null`. 2 low, rejected: the skip line stays on stdout like every
  stage line. 3 low, accepted: `set -euo pipefail` with a missing base.
- **tui** approve-with-changes (16k, 23 s). 1 medium, accepted: one pinned
  line form. 2 medium, accepted in part: no `rehearsal:` prefix, because
  the rehearsal's frame already marks it. 3 medium, rejected: no retry hint,
  because the fallback runs the full suite. 4 low, accepted: merged streams,
  with no TTY.

## Round 2

- backend approve (23k, 14 s). 2 low carried: git's fetch error may print
  the remote URL, which the checkout's extraheader keeps credential-free,
  and the pilots keep their rendered workflows.
- lang:rust approve (27k, 11 s).
- platform approve (26k, 14 s). 2 low carried, no edit.
- unix approve (22k, 15 s).
- tui approve (20k, 20 s). 1 low carried: keep the fetch inside its `if`.

## Codex (final)

approve-with-changes.

- 1 high, accepted: the maintenance paragraph overstated push reuse, so its
  wording now follows `PairVerdict` (tip coverage, `NotPaired`).
- 2 medium, accepted as a wrong-statement fix: rnd drops only five names,
  so a suite declared under another name still runs.
- 3 medium, carried into implementation and done: the Phase 3 test asserts
  the step's real `GITHUB_OUTPUT` and summary.

backend re-ran on the result and approved (26k, 9 s), with finding 3
carried. lang:rust re-ran and approved (31k, 9 s).
