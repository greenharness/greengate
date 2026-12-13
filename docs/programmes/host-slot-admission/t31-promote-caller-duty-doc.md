+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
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

- `reorder.rs`: `promote_in_waiting` carries the one caller paragraph: the
  caller resolves the switch first (`super::host::resolve_promote`, or
  `super::host::promote_from_host`), either returns `(off, warnings)`, the
  caller prints the warnings and calls `promote_off` on `Some(by)`. It notes
  the witness argument (next workspace major, or relais's pin move to 6.x,
  t29), after which `promote_off` goes internal. `promote_in` points to it.
- `reorder.rs`: `promote_off`'s doc no longer says "this crate reads no
  environment", which was false (`session_id()` and `promote_from_host` read it).
- `slot_cmd.rs:71`: the comment says `Promote` takes the session as an argument,
  and that `session_id()` reads the session variables.
- Checks, run on the implementation tree:
  - `cargo clippy -p greenharness-slots -p greengate-runtime --all-targets -- -D warnings`: clean.
  - `cargo doc --no-deps -p greenharness-slots -p greengate-runtime`: 29
    warnings, all existing private-link warnings in other items; none names
    `reorder.rs` or `slot_cmd.rs`. The plan's `RUSTDOCFLAGS="-D warnings"`
    variant fails on the same 29 items, so it cannot pass on main as written.
  - `grep -n "reads no environment" reorder.rs slot_cmd.rs`: empty.
  - `grep -c '\[`promote_off`\]' reorder.rs`: 2, both lines (387, 391) in the one caller paragraph.
- No release.
