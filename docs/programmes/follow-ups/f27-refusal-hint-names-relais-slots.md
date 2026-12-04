+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: the hint always names `greengate slots` (a `SURVEY_COMMAND` const in `marker.rs`); `bin` stays the prefix, so the signature is unchanged and relais gets the fix with a `cargo update` after the next greengate release.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f27-refusal-hint-names-relais-slots.md

- Of the three options: no `relais slots` (the survey lives in `greengate-runtime`, not the shared crate, and the slot directory is greengate's, ADR-0049); no separate parameter (a `pub fn` signature change in a 6.x minor breaks `"6.2"` dependents). The hint assumes greengate is on the host whose slots it owns.
- Pinned in greengate by `marker::tests::another_callers_hint_names_greengate_slots`, which passes `"relais"` over every `Refusal` variant and fails with the old hint.
- Plan: `docs/plans/2026-12-04-refusal-hint-names-greengate-slots.md`.
- Follow-up, filed to the greengate inbox: relais bumps `greenharness-slots` to the release carrying this and pins `see: greengate slots` in a `verify/heavy.rs` test.
