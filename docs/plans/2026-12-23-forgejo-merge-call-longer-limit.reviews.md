# Full reviews: Forgejo merge call gets a longer limit

Round 1 (sonnet), all approve-with-changes:

- **backend** (43k, 64 s): a late merge must not get a shorter limit, exit 75 instead (accepted); caller timeout 600 s (accepted); scope the child-deadline sentence (accepted); state the test's units and sleep (accepted).
- **lang:rust** (48k, 399 s): caller timeout (accepted); units and underflow of the remaining-time formula (moot, the formula is gone); test sleep of 3 s (accepted); wiring test with elapsed set back (moot, the deadline no longer depends on elapsed).
- **tui** (26k, 33 s): caller timeout (accepted); the merge can be silent for minutes, name the limit first (accepted).
- **unix** (40k, 48 s): the same two (accepted).

Round 2 (sonnet):

- **backend** (29k, 36 s): approve. **lang:rust** (36k, 42 s): approve.
- **tui** (24k, 28 s) and **unix** (24k, 28 s): approve-with-changes, one low finding each: the exit 75 row of `docs/ship.md` must also cover green checks with no time left to merge (carried into implementation).

Final review, **codex** (high effort): rework.

- high: the fast-forward after a verified merge is outside the 595 s budget (its fetch alone may take 60 s). Rejected here: it is so today, where a merge asked at 545 s can be verified at 595 s, and this plan does not make the end later (590 s at most). The merge is done by then and a rerun says `already merged`. Reported as a follow-up.
- low: the `prog/` branch prefix is not in the declared list. Rejected: programme branches land under it (greengate#834, #830).
