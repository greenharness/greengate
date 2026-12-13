+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The heartbeat live row overstates its wait bound

## Question

The live row of the queued heartbeat says "at most 59m00s", which overstates
the bound for 11 of 35 waits. Each check has its own bound: 60 s for
`slotWait` and 600 s for `warnSlotWait`. Should the live row name each check's
own bound?

## Look at

- The live row in the t20 heartbeat plan, and its wait-bound text.
- The code that sets `slotWait` and `warnSlotWait` for each check.

## Answer looks like

The live row names each check's own bound, and the bounds it names match the
code for all 35 waits.

## Resolution

gist: the queued heartbeat names each check's own bound and setting (`slotWait`, `warnSlotWait`, else `timeout`); a deferring check that waits on a sibling moves its row's end to the timeout.

Yes: the live row now counts down from the check's own bound. Plan
docs/plans/2026-12-04-heartbeat-wait-bounds.md; change in `host_slots.rs` and
`live.rs`, covered by `a_queued_note_counts_down_to_the_ceiling` and
`a_wait_names_the_setting_that_ends_it`.
