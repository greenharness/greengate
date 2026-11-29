+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# A relais waiter killed in line leaves an end row in `waits.jsonl`

## Question

relais has no SIGINT/SIGTERM handler, so a run killed while it waits in the
host-slot line leaves a wait in `waits.jsonl` with no end row (no `admitted`,
`deferred` or `stalled`). With t33's 1800 s window, waits are longer and a kill
in line is likelier, and the Destination's workday count reads `waits.jsonl`.
Should relais write an end row (for example `cancelled`) when it is killed or
cancelled in line, and what does the crate already offer for that?

## Look at

- relais `crates/relais/src/verify/heavy.rs` (the `wait_in_line_paced` call
  and its `LeaseStop` mapping) and how a run's cancel reaches the wait.
- `greenharness-slots` (amont `crates/greenharness-slots/src/lib.rs`): the
  journal's outcomes, and whether a waiter's drop writes anything.
- `waits.jsonl` rows for relais pids with a wait start and no end.

## Answer looks like

- How many relais waits in the journal have no end row, and what ended them.
- A decision: write an end row on cancel/kill (a relais or crate change, with
  the signal handling it needs), or have the counts read an unclosed wait as a
  kill, with the reason.
