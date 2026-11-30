+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont", "relais"]
+++
# The marker refusal hint names `relais slots`, which does not exist

## Question

`greenharness_slots::refused_line(bin, marker)` uses `bin` both as the
line's prefix and in its hint, `see: {bin} slots`. relais passes `"relais"`
and has no `slots` subcommand. So the `dead_pid`, `slot_free`, `io`,
`bad_record` and (from 6.2) `bare` hints send a relais user to a command
that is not there. Should the crate take the slots command separately,
always name `greengate slots`, or should relais grow a `slots` command?

## Look at

- `crates/greenharness-slots/src/marker.rs`, `refused_line`.
- relais `crates/relais/src/verify/heavy.rs` (`HostMarker`, the line it
  prints).
- Found in relais's t15 phase-3 slice (relais#670).

## Answer looks like

- A relais refusal line whose hint names a command that runs, pinned by a
  relais test. If the crate's signature changes, it is released with the
  next greengate minor, and relais follows.
