# Full reviews: Two suite tests stop assuming an idle host

## Round 1 (body 3b64c56bd6c9)

- backend (sonnet, 24k, 20 s), approve-with-changes: red proof needs a named load and old-vs-new runs, item 2 too (accepted); item 3 outside the phase's file list (accepted); `unwrap_or(0)` on a vanished child spins 120 s (accepted, code); 6 s cover cost unstated (carried); 6 s is a margin, not a fix (accepted).
- lang:rust (sonnet, 21k, 23 s), approve-with-changes: `yes` leaks when a panic precedes `kill` (accepted); test comment says 0.5 s headroom, plan 0.25 s (accepted, code); item 2 red proof (accepted, merged with backend 1); why 700 vs 500 (carried, code comment).
- tui (sonnet, 17k, 15 s), approve-with-changes: `yes` leak (high, accepted); failure messages name numbers (accepted); no progress output (no change); the follow-up names its command (accepted).
- unix (sonnet, 16k, 16 s), approve-with-changes: drop guard (high, accepted); 50 ms full process walks, now 200 ms (accepted); named load generator (accepted, merged with backend 1); pgrep after runs (accepted).

## Round 2 (body d0e7cc96d391)

- backend (sonnet, 21k, 17 s), approve-with-changes: k=0 fallback for the red proof (carried); 6 s cover wall time recorded (carried); fail-at-once when the child exits (carried, code); "test code only" wording in Code review (carried).
- lang:rust (sonnet, 15k, 9 s), approve-with-changes: state that the poll interval only sets overshoot (carried, code comment); guard's `Drop` ignores `kill`/`wait` errors (carried, code); command target `it` correct.
- tui (sonnet, 16k, 9 s), approve-with-changes: cap message gives reading, target, cap and next step (carried, code); follow-up command redirects to a file (carried); a long plan line (no change).
- unix (sonnet, 16k, 9 s), approve: pgrep counts before and after, name the fake's argv token (carried); follow-up redirect and cargo's own exit code (carried).

codex: not run (drive session).
