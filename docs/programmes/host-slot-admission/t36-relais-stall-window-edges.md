+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# relais's stall window: a next step in its message, and two edges of its setting

## Question

Three small gaps from relais#657 (t33's review), each a relais change:

1. The host-slot stall message ("the host slot line made no progress for
   <n> s at position <p>") names no next step. A run can now wait up to
   30 min before it shows. Should it say what to run (for example
   `greengate slots`)?
2. The engine test that the run's budget reaches the wait passes silently when
   `GREENHARNESS_SLOT_STALL_S` is set in the environment. It should clear or
   fix the variable.
3. A non-UTF-8 `GREENHARNESS_SLOT_STALL_S` is read as unset and not reported
   (`stall_window_for`, the same as before #657).

## Look at

- relais `crates/relais/src/verify/heavy.rs` (`stall_window_for` and the
  `LeaseStop::SlotLine(Stalled)` message), `crates/relais/src/runner/engine.rs`
  and the engine test #657 added.

## Answer looks like

- One relais PR covering the three, with a test for each, or a line per item
  saying why it is left as is.
