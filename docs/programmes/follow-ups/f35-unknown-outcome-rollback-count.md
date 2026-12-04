+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
due = "2026-12-11"
+++
# Count unknown outcomes a week after 6.11.0

## Question

The f34 plan's rollback measure: in the week after greengate 6.11.0, how many lands with owed gates printed a `did not pass` line, and what share of them said `unknown`? Roll back (or fix the writer or reader) if `unknown` is more than 5% of those lands. A refused land's unreached gates also read `unknown`, so refused lands must be left out of the count (backend review of #611).

## Look at

- `docs/plans/2026-12-04-land-unpassed-owed-gates.md`, Verification ("After release") and the decision log's carried findings.
- Land receipts and `--json` output (`gates.unpassed`, `status`) on this machine, for lands from 2026-12-04 to 2026-12-11.
- `crates/greengate-runtime/src/land_outcomes.rs` (the reader).

## Answer looks like

Three numbers (lands with owed gates, lands that printed `did not pass`, the `unknown` share among non-refused lands), with the command that produced them, and a verdict: keep, or a fix ticket naming the broken side.
