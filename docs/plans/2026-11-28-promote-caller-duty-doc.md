---
status: active
branch: fix/hsa-t31
repos: [amont]
adrs: []
plan-id: p-01M8HPKK4FFC7ZCYHTNFQENNDH
---
# Document the promote switch as the caller's duty

## Review panel
👉 **Decide:** none — approve if writing the caller's duty into the crate's docs, with no witness until the next major, is the fix.
📍 amont · docs only, no release · next: implement on fix/hsa-t31. Panel: architect, backend, lang:rust, po, tui, unix (opus), Codex.
**Changed by review:** `super::host::` links and a `promote_off` doc fix; t31 close-out in the ticket and map; checks made observable.
**Verdicts:** 1 approve, 5 approve-with-changes, round 2 backend approve-with-changes; 4 carried into implementation; words 370 → 484 (×1.31, the growth is wrong-statement and check fixes, exempt); remove 0, merge 0.
📄 Full reviews: [reviews](2026-11-28-promote-caller-duty-doc.reviews.md)

## Picture

```
 promote_in / promote_in_waiting     (no switch argument)
        ^
        | caller first: resolve_promote / promote_from_host
        |   Some(OffBy)? yes: promote_off(..)   no: promote_in*(..)
```

The picture shows the one thing a caller must do before the crate's promote:
resolve the switch, and call `promote_off` when it is on. Docs only.

## Goal

`greenharness-slots`' `promote_in` and `promote_in_waiting` take no switch: a
caller must resolve `greengate.hostPromote` first and call `promote_off` on
`Some(_)`. Today that duty is written nowhere a caller reads it, and the one
comment that describes it (`greengate-runtime/src/slot_cmd.rs:71`, "the crate
reads no environment for it") is wrong about `session_id()`, which does read
the session variables. Programme `docs/programmes/host-slot-admission`, ticket
t31. Source decision: t29 (kept the switch out of `promote_in*` until the next
workspace major).

## Non-goals

- No behaviour change, no signature change, no witness type (t29 keeps those
  for the next major).
- No release, no version bump.
- No change to `resolve_promote`, `promote_from_host` or `slot_cmd.rs`'s code.

## Code review
- amont: lang:rust (backend, unix, tui left out: doc comments only, no output or behaviour change; architect left out: no contract change)

## Behaviour

Docs only.

1. `crates/greenharness-slots/src/reorder.rs`: a doc paragraph on `promote_in`
   and on `promote_in_waiting`. It says the caller resolves the switch first
   (linked as [`super::host::resolve_promote`], or
   [`super::host::promote_from_host`] for a client with no rows of its own),
   and calls [`promote_off`] on `Some(_)`. This function does not check the
   switch. A witness argument is planned for the next workspace major or for
   relais moving its pin to 6.x, whichever comes first (t29); `promote_off`
   then goes internal. Links are written `super::host::…`: `host` is not in
   scope inside `reorder`.
2. `crates/greenharness-slots/src/reorder.rs` `promote_off` doc (~line 451):
   drop "this crate reads no environment". The promote functions read none,
   but `session_id()` and `host::promote_from_host` do.
3. `crates/greengate-runtime/src/slot_cmd.rs` line 71: the comment says what
   the code does. `Promote` takes the session as an argument, so the promote
   functions read no environment; this binary reads the session with
   `greenharness_slots::session_id()` (its `SESSION_ENVS`), and resolves the
   switch with `host_slots::promote_switch` just below.
4. Ticket t31 gets `status = "closed"` and a Resolution; map.md gets one
   `(t31-promote-caller-duty-doc.md)` line under Decisions so far. Nothing
   else in the programme changes.

## Verification

- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots -p greengate-runtime`
  exits 0 (a broken intra-doc link fails it; without the flag it is a warning).
- `cargo clippy -p greenharness-slots -p greengate-runtime --all-targets -- -D warnings`
  is clean.
- `grep -rn "reads no environment" crates/` prints nothing (before: two lines,
  `reorder.rs` and `slot_cmd.rs`).
- `grep -n "promote_off" crates/greenharness-slots/src/reorder.rs` shows the
  link in the docs of both `promote_in` and `promote_in_waiting`.
- `git diff --stat origin/main...HEAD` lists exactly the two Rust files, the
  ticket, map.md and this plan.
- `relais programme check docs/programmes/host-slot-admission` exits 0.

## Decision log

- 2026-11-28: t31 ticket agent (driver perso-f7 wave). Docs only; the switch
  stays in the caller until the next workspace major (t29).

<!-- panel: repos=amont reviewers=architect,backend,lang:rust,po,tui,unix,codex body-sha=2863b80613fc -->

