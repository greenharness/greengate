+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# Document the promote switch as the caller's duty

## Question

[t29](t29-promote-switch-in-crate-api.md) kept the switch out of
`promote_in*` until the next major. Say so where a caller reads it, and fix
the comment that contradicts the code.

## Look at

- `crates/greenharness-slots/src/reorder.rs` (`promote_in`,
  `promote_in_waiting`, `promote_off`) and `src/host.rs`
  (`resolve_promote`, `promote_from_host`).
- `crates/greengate-runtime/src/slot_cmd.rs:71` ("the crate reads no
  environment for it", about `session_id()`, which reads it:
  `greenharness-slots/src/lib.rs:453-454`).

## Answer looks like

- A doc line on `promote_in` and `promote_in_waiting`: the caller resolves
  the switch first (`resolve_promote`, as greengate's `host_slots::promote_switch` does, or `promote_from_host`) and calls
  `promote_off` on `Some(_)`; a witness argument is planned for the next
  major (t29).
- The `slot_cmd.rs:71` comment says what the code does. Docs only: no
  behaviour change, `cargo doc` and clippy clean. Merged through a PR.
