+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Assert the rebase-first headline in the behind refusal test

## Question

When `greengate land` refuses a head behind its base (a trial merge that conflicts, or a path that changed on both sides), it prints a `; rebase first` headline. The behind-refusal integration tests check the reason and the refusal, but nothing asserts that the headline is printed. Add that assertion so a change to the message is caught.

The refusal path is the one f98 kept (ADR-0031): overlap, conflict and an unreadable answer still refuse with `behind-base`.

## Look at

- `crates/greengate/tests/it/flows/land.rs`: the `assert_behind_refusal` helper, and the tests that call it. Confirm the helper still exists before editing.
- `crates/greengate/src/` where `land` prints the `rebase first` line, to copy its exact text.

## Answer looks like

- `assert_behind_refusal` checks that the output contains `; rebase first`, and every behind-refusal test that uses it still passes.
- The land integration tests pass, and the new assertion fails when the headline text is changed.
