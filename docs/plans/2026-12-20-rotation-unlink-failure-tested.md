---
status: active
branch: prog/follow-ups/f302-greengate-rotation-unlink-failure-untested
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f302-greengate-rotation-unlink-failure-untested
---
# A rotation whose unlink fails is tested

## Goal

Pin what the journal rotation does when `link` succeeds and `unlink` fails:
no row is dropped, a duplicated row is counted at most twice, and the next
rotation never overwrites the rotated file.

## Non-goals

- Changing the rotation's behaviour; only a test seam.

## Code review

- greengate: none — a test-only change with a 10-line seam (`rotate_with` takes the unlink as a parameter, `rotate` passes `fs::remove_file`).

## Behaviour

`rotate` delegates to `rotate_with(.., remove)`; the journal unlink and the
undo of the link both go through `remove`. Two tests in `reorder.rs`: the undo
succeeds (no rotated file, row counted once); the undo fails too (journal and
rotated file both hold the row, counted twice, the next rotation takes a new
name and leaves the first file unchanged, no row dropped).

## Verification

`cargo test -p greenharness-slots a_failed_unlink` runs `a_failed_unlink_undoes_the_link_and_keeps_the_row_once` (unlink of the journal fails: no rotated file, count `[since+1]`) and `a_failed_unlink_and_a_failed_undo_duplicate_a_row_but_drop_none` (every removal fails: one rotated file, count 2, then a new name, first file unchanged, the doubled row counted 2 times, the newer one 1); clippy `-D warnings` clean.

Observed: `cargo test -p greenharness-slots a_failed_unlink` → `test result: ok. 2 passed; 0 failed`; `cargo clippy -p greenharness-slots --all-targets -- -D warnings` → exit 0.
