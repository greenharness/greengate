# Full reviews: greengate ship takes a merge turn

## Round 1 (body a1d69a271eea)

- backend, approve-with-changes (56k, 96 s): say which ends leave; two missing checks; the cost of a place nobody reruns; SIGHUP; the picture's no-line path. All accepted.
- lang:python, approve-with-changes (53k, 86 s): SIGKILL after 200 ms orphans the script's git; tests used the host's script; `~` not expanded; missing checks. Accepted. Rejected: a floor for `leave`'s time, since it would pass the 600 s tool kill.
- lang:rust, approve-with-changes (84k, 180 s): test isolation and the fake git; Phase 3's files; missing checks; no `leave` after exit 10. All accepted.
- tui, approve-with-changes (34k, 33 s): stderr for the script's line; drop its `next:`; announce the wait; a `next:` at exit 11; the 30 minutes. All accepted.
- unix, approve-with-changes (41k, 46 s): the orphaned push; the stream; `--type=path`; SIGHUP. All accepted.

## Round 2 (body eb63c6b3d078)

- unix: approve. backend, lang:python, lang:rust, tui: approve-with-changes.
- Applied: the cut-off test must fail with the 200 ms grace; the grace is wall clock.
- Carried into implementation: `leave` on closed pull requests too; tests for `~` and for no `--delete` on stderr; step 1 also runs before an early `leave`; a line before `leave` after a signal; "joins at the back" only once `leave` succeeded; the command spelled out at exit 11; "take exits 10" wording.

## Codex (final review)

- approve-with-changes. Accepted: a retargeted pull request must not merge under the first base's turn.
- Rejected: a `--min-valid-for` lease option in the script. The skill has the same limit, the base check still refuses a head behind its base, and the worst cost is one CI round.

## Final body (a04c50558087)

- backend: approve.
