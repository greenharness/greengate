# f42: cwd moves restore on panic — full reviews (reference)

## Round 1 (sonnet)
- backend: approve-with-changes (17k, 15 s). 1 medium phase count 47 vs 46, accepted; 2 low review panel pending, rejected (filled after the panel); 3 low instrumentation not repeatable, accepted; 4 low field order unchecked, rejected (code comment states it).
- lang:rust: approve-with-changes (18k, 19 s). 1 low count, accepted; 2 low one-spelling grep, accepted; 3 low non-reentrant lock, accepted.
- tui: approve-with-changes (13k, 9 s). 1 medium count, accepted; 2 low restore message content, accepted; 3 low field order, rejected (comment, and the test re-takes the lock).
- unix: approve-with-changes (14k, 12 s). 1 low count, accepted; 2 low unreadable cwd or partial move, rejected (a failed chdir leaves the cwd unmoved); 3 low field order, rejected (duplicate).

## Round 2 (sonnet, resumed)
- backend: approve (20k, 6 s); new low: the grep should expect exactly one code hit, carried into implementation.
- lang:rust: approve (21k, 5 s); new low: message wording, fixed in code ("restore cwd to").
- tui: approve (16k, 6 s); new low: `rg -U` for multi-line calls, carried.
- unix: approve (17k, 6 s); none new.

## Codex (high effort)
- approve-with-changes. 1 medium: `eprintln!` in `Drop` can panic when stderr fails; carried into implementation: the drop now writes with `writeln!` and discards the result. 2 medium: the test passed even if the constructor panicked before moving; carried: the closure records the cwd it entered, asserted outside `catch_unwind`, and a constructor-panic mutant fails the test.
