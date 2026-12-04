+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# An end-to-end test that a lost note reads `unknown`

## Question

The f34 plan promises that a run note an older greengate rewrote (dropping the `covered` line), or one that cannot be read, makes land report the gate as `unknown`, never `passed`. Only unit tests cover the reader. What seam lets an integration test inject a lost or unreadable note between the pre-stage and land's read, and does the land then name the gate `unknown`?

## Look at

- `crates/greengate-runtime/src/land_outcomes.rs` (the reader, `covered` handling).
- `crates/greengate/tests/it/land.rs`, `unpassed_gates_are_in_the_json_and_the_receipt`.
- The plan's decision log, 2026-12-04 review of the pushed tree (backend).

## Answer looks like

A test in `crates/greengate/tests/it/land.rs` that removes or corrupts the note after the pre-stage and asserts `gates.unpassed` holds the gate with `unknown`, plus the seam it needed.
