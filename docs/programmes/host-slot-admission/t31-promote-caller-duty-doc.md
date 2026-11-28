+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

Done as docs only, plan [2026-11-28-promote-caller-duty-doc.md](../../plans/2026-11-28-promote-caller-duty-doc.md)
(branch `fix/hsa-t31`).

- `reorder.rs`: `promote_in` and `promote_in_waiting` each say the caller
  resolves the switch first (`super::host::resolve_promote`, or
  `promote_from_host`), prints the warnings, and calls `promote_off` on
  `Some(by)`. A witness argument waits for the next workspace major or relais's
  pin move to 6.x (t29).
- `reorder.rs`: `promote_off`'s doc no longer says "this crate reads no
  environment", which was false (`session_id()` and `promote_from_host` read it).
- `slot_cmd.rs:71`: the comment says `Promote` takes the session as an argument,
  and that `session_id()` reads the session variables.
- Checks: clippy `-D warnings` clean for both crates. `cargo doc` has 29
  warnings, all existing private-link warnings in other items, none in
  `reorder.rs` or `slot_cmd.rs`. The plan's `RUSTDOCFLAGS="-D warnings"` gate
  cannot pass on main as written (its 29 errors predate this change), so the
  doc check is scoped to the two touched files. The scoped "reads no
  environment" grep is empty; `[`promote_off`]` links appear twice in
  `reorder.rs`. No release.
- From review, carried and handled in the doc text: the caller destructures
  `(off, warnings)` and prints the warnings, and `Some(by)` means promotion is
  off.
