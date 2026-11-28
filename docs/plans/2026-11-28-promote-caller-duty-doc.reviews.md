# Reviews: promote switch as the caller's duty

## Full reviews

- architect (opus), round 1 approve-with-changes, 32k tokens, 31 s: `promote_off` doc wrong too; witness triggers (next major or relais pin 6.x); session reason; `super::host::` links. Applied.
- backend (opus), round 1 approve-with-changes, 32k tokens, 28 s: `promote_off` doc; `-D warnings` for the doc gate; verification observable. Applied.
- backend (opus), round 2 approve-with-changes, 30k tokens, 30 s: round-1 findings resolved; carried: grep scope (medium, `lib.rs:1190` stays), promote_off link count (low).
- lang:rust (opus), round 1 approve-with-changes, 31k tokens, 37 s: `super::host::` links (high); `-D warnings` gate (high); `promote_off` doc (medium); session reason (low). Applied.
- po (opus), round 1 approve-with-changes, 26k tokens, 26 s: `promote_off` doc; ticket and map close-out; grep check. Applied.
- tui (opus), round 1 approve, 22k tokens, 12 s: no change to command-line output.
- unix (opus), round 1 approve-with-changes, 30k tokens, 33 s: `super::host::` links; `promote_off` doc; wording; `git diff ...HEAD`. Applied.
- codex, final review (high effort), approve-with-changes, tokens not reported, wall time not measured: carried: the caller must destructure `(off, warnings)` and print the warnings (medium); "when it is on" reverses the switch (`Some(_)` means off) (low). Both carried into implementation, where the doc says it correctly.

Carried into implementation (not edited, per round 2 and final review):
- Scope the grep for "reads no environment" to `reorder.rs` and `slot_cmd.rs`; `lib.rs:1190` stays.
- Check `promote_off` link count with `grep -c` (expect 2).
- Caller doc: destructure `(off, warnings)`, print warnings, `promote_off` on `Some(by)`.
- Wording: `Some(_)` means promotion is off, not on.
