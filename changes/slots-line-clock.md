- **`greenharness-slots` lets a caller wait in line on its own clock (f11).**
  `wait_in_line_clocked` is `wait_in_line_paced` with the time read from a
  `LineClock` the caller passes. A `LineClock` has two methods, `monotonic`
  and `wall_ms`. The crate still reads the `admitted-at` stamp itself and
  applies the same stall rule. relais uses this to test a stalled line on a
  hand-moved clock instead of real time. Nothing else changes:
  `wait_in_line_paced` keeps its signature and its real clocks.
