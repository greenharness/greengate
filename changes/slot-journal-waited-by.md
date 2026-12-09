- **`greenharness-slots` journals what an admitted waiter waited for.** Each
  `admitted` row of `waits.jsonl` gains `"reason"` (the cause that took the
  most time: `behind`, `full`, `load`, `ramp` or `none`) and `"behind_ms"`,
  `"full_ms"`, `"load_ms"`, `"ramp_ms"`, the milliseconds spent under each.
  The time between one non-admitting poll and the next is charged to the
  reason the first gave, so a waiter that stood behind others and then on the
  ramp is not recorded as ramp-only. A `handed` row (a wait of nothing), a
  `now` row and a `timeout` row carry none of the fields, and an absent
  `"reason"` means not measured, not `none`. New public items: `WaitedBy`,
  `Lease::waited_by` and `WaitContext::waited_by`. Old rows and old readers
  are unchanged: the fields are additive.
