---
status: done
branch: prog/follow-ups/f20-heartbeat-wait-bounds
repos: [amont]
adrs: [ADR-0022]
ticket: greengate:follow-ups/f20-heartbeat-wait-bounds
---
# The queued heartbeat names each check's own wait bound

## Goal

The queued heartbeat counts down from `greengate.timeout` ("at most 59m00s")
though an `onBusy defer` check ends at `slotWait` (60 s) and a bounded `warn`
check at `warnSlotWait` (600 s): 11 of 35 measured waits. The row names each
check's own bound and the setting behind it.

## Change

- `host_slots::before_spawn` hands the stage the plan's bound
  (`bounds.ceiling`) and `bound_setting(..)`: `greengate.slotWait` for
  `onBusy defer`, `greengate.warnSlotWait` for a bounded `warn` check,
  else `greengate.timeout`. When a deferring check goes on to wait on its own
  siblings, the row's bound moves to the ceiling, counted from the same start.
- `live::Stage::queue` carries it; `Row.queue_bound` reads it; `queued_note`
  prints it. A row with no bound falls back to the timeout, as before.
- Tests: `queued_note` with each setting; `bound_setting` per policy.

## Non-goals

The wait itself, the 80-column region row, the journal.
