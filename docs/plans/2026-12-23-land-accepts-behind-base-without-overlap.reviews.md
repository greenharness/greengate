# Full reviews: f98, land accepts a behind head with no overlap

All seats ran on sonnet; Codex ran at high effort.

## Round 1

- backend: approve-with-changes (65k, 106 s). 1 blocking `adds=contract`; 2 high overlap read order; 3 high hook retry pushes an unjudged HEAD; 4 medium journal on `Landed` with `pushed`; 5 medium `diff.relative` hides paths; 6 medium step 1d interim cost; 7 medium detached accept test. All accepted.
- lang:rust: approve-with-changes (47k, 51 s). 1 high hook retry; 2 high porcelain diff obeys user config; 3 medium overlap order; 4 medium plans-included test; 5 low journal has no head sha. All accepted.
- tui: approve-with-changes (36k, 45 s). 1 high an overlap refusal does not say why; 2 medium line length and dry run "landing"; 3 medium `--detach` shows nothing; 4 low docs. All accepted.
- unix: approve-with-changes (45k, 36 s). 1 high `diff.relative`/`diff.ignoreSubmodules`; 2 medium journal before push; 3 low dry run "landing" (rejected for tui's wording).

## Round 2

- backend: approve-with-changes (41k, 33 s). 1 high a skipped re-check on retry fails open: accepted.
- lang:rust: approve-with-changes (38k, 48 s). 1 medium journal assert in the retry test; 2 low gitlink test: carried into implementation.
- tui: approve (22k, 21 s).
- unix: approve-with-changes (41k, 37 s). 1 low `overlap: []` ambiguous; 2 low skipped re-check: accepted (with architect's).
- architect (first seated): approve-with-changes (55k, 57 s). 1 high skipped re-check; 2 medium ADR must restate surviving clauses; 3 medium nullable overlap and `unread`; 4 medium journal the base sha; 5 low stale comments (carried). 1–4 accepted.
- po (first seated): approve-with-changes (32k, 49 s). 1 high release before t35 costs more than today; 2 medium journal base sha and a rollback count. Accepted.

## Confirmation on the final body

- backend: approve-with-changes, 1–3 low (retry refusal wording and `pushed`; schedule the two-week count; a comma): carried.
- lang:rust: approve.
- tui: approve-with-changes, 1 medium a skipped re-check needs its own wording: carried into implementation.
- unix: approve.
- architect: approve-with-changes, 6 medium hold the merge, not the release, until t35: deliberate (the ticket's Done-when requires the merge; t35 is open and unstarted; the release hold goes to the fold as a ticket blocked by t35).
- po: approve-with-changes, 3 low a ticket must own the hold and the count: taken as a leftover for the fold.

## Codex (final)

approve-with-changes. 1 high an accepted verdict can ride a HEAD that moved during the push loop; 2 high the non-unix git reader turns a failed read into an empty overlap. Both applied.

## After the Codex edits (delta)

- backend: approve-with-changes, 1 low unit-test the non-unix read decision (carried).
- lang:rust: approve-with-changes, 1 low a helper reading cap + 1 with a unit test (carried).
- tui, unix, po: approve. tui notes the moved-HEAD refusal should not say "a merge would refuse it".
- architect: approve-with-changes, 7 low ADR-0031 names the two unjudged-head refusals (carried).
