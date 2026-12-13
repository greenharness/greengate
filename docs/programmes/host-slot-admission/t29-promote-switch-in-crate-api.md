+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The promote switch is an argument of the crate's promote

## Question

`greenharness-slots`' `promote_in` and `promote_in_waiting` are public and
do not check `greengate.hostPromote`. A caller must call
`promote_from_host` first, and only `greengate slot promote` does that
today ([t23](t23-promote-off-switch.md), architect review of its
close-out). Should the resolved switch (`PromoteSwitch`, or
`Option<OffBy>`) become an argument of `promote_in*`, so that a caller
that skips it does not compile, before any other crate consumer (relais on
crate 6) promotes directly?

## Look at

- `crates/greenharness-slots/src/reorder.rs` (`promote_in`,
  `promote_in_waiting`, `Refused::Off`) and `src/host.rs`
  (`resolve_promote`, `promote_from_host`).
- `crates/greengate-runtime/src/slot_cmd.rs`, the one caller.
- relais: whether it calls any `promote_*` (t24 found that it does not).

## Answer looks like

- The API change, as a crate major or minor (semver reasoning), or a
  recorded reason to keep the caller's duty with its doc line. If changed,
  a build ticket or plan, with the effect on relais's `"5.5"` pin.

## Resolution

Keep the caller's duty, with its doc line, until the crate's next major.
Build of the doc line: [t31](t31-promote-caller-duty-doc.md).

- `reorder.rs:366` `promote_in` and `:382` `promote_in_waiting` take no
  switch; `:457` `promote_off(dir, request, by: OffBy)` is the refusal entry.
  The switch is `Option<OffBy>` from `host.rs:308` `resolve_promote` and
  `:374` `promote_from_host` (no `PromoteSwitch` type exists).
- The one production caller is `greengate-runtime/src/slot_cmd.rs:81-86`,
  through greengate's `host_slots::promote_switch` (`host_slots.rs:170-180`),
  which calls `resolve_promote` with its own env closure. No code calls
  `promote_from_host`. Separately, the comment at `slot_cmd.rs:71` ("the
  crate reads no environment for it") is about `session_id()`, which does
  read `CLAUDE_CODE_SESSION_ID` itself (`greenharness-slots/src/lib.rs:453-454`).
- relais's production code calls no `promote_*`; its tests call
  `greenharness_slots::promote_in` directly (`crates/relais/src/verify/heavy/tests.rs:1589,1595`).
  relais pins `greenharness-slots = "5.5"` (`<6.0`), and the switch API is
  6.0.0, so no other consumer can reach an unswitched promote on 6.x today.
- `greenharness-slots` shares the workspace version (6.0.0) with greengate,
  so a signature change to a public fn is a 7.0.0 for both.

Why not now: making `promote_in*` take a witness (a newtype only
`resolve_promote`/`promote_from_host` construct) is the only option that
makes a skipped switch fail to compile, but it costs a workspace major for
a risk no caller has, and a caller can still pass a fake env closure. An
additive `promote_switched` (6.x minor) would not meet the goal. When the
workspace next takes a major, or relais moves its pin to 6.x, do the witness
change then: `promote_in`/`promote_in_waiting` take it, `promote_off` goes
internal, `slot_cmd.rs:81-86` and relais's two test calls follow.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/host-slot-admission/t29-promote-switch-in-crate-api.md
