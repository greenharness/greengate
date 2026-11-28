+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais", "amont"]
+++
# Does relais's host-slot wait still end on a 300 s stall?

## Question

[t21](t21-slot-run-waits-past-a-stall.md) took the stall window out of
`greengate slot run` (greengate 6.1.0): it waits to its `--max-wait`. relais
0.96.1 still ends its own host-slot wait on one: t27's probe run
run-6615b3d77a443-1201 ended `blocked (admission_wait_exhausted)`, "the host
slot line made no progress for 300 s at position 1", right after
`slot promote` moved it to index 0 of the queue. Should relais's host-slot
wait also run to its budget, as t21 decided for `slot run`? And is "position
1" relais counting from 1, or did the promoted job lose the head?
([t16](t16-coordinator-queue-moving-line.md) asks the same of the
coordinator queue, a different wait.)

## Look at

- relais `crates/relais/src/runner/launch.rs` (the `gate.admit` loop) and
  where relais 0.96.1 calls `greenharness_slots` with a stall window (crate
  5.5, `GREENHARNESS_SLOT_STALL_S`).
- The relais ledger for run-6615b3d77a443-1201 and
  `waits.jsonl` rows for id `4609-0` (2026-11-28 ~20:34–20:40 CET).
- t21's Resolution and ADR-0022 (amended 2026-11-28).

## Answer looks like

- How relais's host-slot wait ends today (code reference), how many relais
  runs blocked `admission_wait_exhausted` on a host-slot stall in the last 7
  days, and whether the line was moving.
- A decision: drop the stall for relais too (a build ticket), or keep it with
  the reason; and the meaning of "position 1".
