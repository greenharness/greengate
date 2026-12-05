+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: relais's host-slot wait line names a held slot with no record `N unrecorded`, greengate's word since 6.13, instead of `N unknown (old client)`.

- relais#720 (merged): `behind()` in `verify/heavy.rs`; pinned by `a_held_slot_with_no_record_is_named_unrecorded`. No dependency bump: `greenharness-slots` `Queue.unknown` is unchanged, only the wording differs, so no greengate release was waited on.
- f46 is not bundled: it touches the marker refusal hint, not this line.
- Plan: relais `docs/plans/2026-12-05-slot-line-says-unrecorded.md`. Unreleased in relais; the change note is `changes/slot-line-says-unrecorded.md`.
