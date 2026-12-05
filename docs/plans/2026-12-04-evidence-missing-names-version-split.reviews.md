# Full reviews: f40 evidence-missing names the version split

## Round 1 (sonnet)

- backend, approve-with-changes (17k, 15 s): 1 high, call site of the re-check (accepted); 2 high, detection rule (accepted); 3 medium, probe failure mode (accepted); 4 medium, env value hygiene (accepted); 5 medium, symlink integration case (rejected: `split_with` unit test covers it); 6 low, merge phases (rejected: one PR); 7 low, Code review reason and no-metric line (accepted).
- lang:rust, approve-with-changes (27k, 36 s): 1 high, `split_with` seam and a test that fails on the shortcut; 2 high, read-once-and-remove env var; 3 medium, failed probe is no split; 4 medium, unix-only land test asserting the remote ref; 5 medium, failed hash reads as not recorded; 6 low, unset-env hook case. All accepted.
- tui, approve-with-changes (14k, 16 s): 1 medium, 80 columns; 2 medium, one block not one line per gate; 3 medium, never print an unread version; 4 low, name the command to run first with real arguments; 5 low, assert 80 columns and no ESC. All accepted.
- unix, approve-with-changes (14k, 18 s): 1 medium, probe failure rule (accepted, no warning line); 2 medium, real arguments (accepted); 3 low, shell-quote paths (accepted); 4 low, env var scope (accepted); 5 low, colour (rejected: plain eprintln, ESC asserted absent).

## Round 2 (sonnet, resumed)

- backend, approve-with-changes (26k, 13 s): all resolved. Carried: Goal wording ("the stamp's version" only when confirmed); state the land test is `#[cfg(unix)]` with portable production code; old/new env interplay covered.
- lang:rust, approve-with-changes (32k, 11 s): all resolved. Carried: remove `GREENGATE_LAND_VERSION` unconditionally where `land_env()` runs; use its value only when `GREENGATE_LAND` parses.
- tui, approve-with-changes (19k, 7 s): all resolved. Carried: one indent for list and explanation, deeper for the command; split land's long reason line in two.
- unix, approve (19k, 7 s): all resolved, nothing new.

codex: not run (ticket session).
