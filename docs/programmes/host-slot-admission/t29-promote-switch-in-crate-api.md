+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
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
