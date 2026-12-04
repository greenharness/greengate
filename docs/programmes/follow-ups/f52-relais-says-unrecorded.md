+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# relais says "unrecorded", not "unknown (old client)"

## Question

When a held slot has no live record, `behind()` in relais's `verify/heavy.rs` still prints "N unknown (old client)". Since 6.13, greengate says "N unrecorded" for the same case (f32). Make relais use greengate's wording.

If the change depends on a greengate release that relais doesn't use yet, report HELD and name the release. Bring this together with "relais's slot refusal stops pointing at `relais slots`" (f46) when both wait on the same release.

## Look at

- relais `verify/heavy.rs`, `behind()`.
- greengate f32's change and the release that carries it.

## Answer looks like

A merged relais PR in which a held slot with no record shows as "N unrecorded", and a test pins that line.
