---
status: active
branch: prog/host-slot-admission/t45-relais-slot-line-vanishes
repos: [greengate]
ticket: greengate:host-slot-admission/t45-relais-slot-line-vanishes
adrs: []
---
# A vanished slot directory does not end a wait

## Goal

On 2026-12-19 00:13Z the slot directory vanished and four relais runs ended
`admission_wait_exhausted` (ENOENT x3). A waiting job must survive that.

## Change

`greenharness-slots`: `Waiter::poll_with` makes the directory again and takes a
ticket at the back when `queue/` is gone (`join_queue` factored out of
`Waiter::new_in_on`). Test: `a_waiter_rejoins_a_line_whose_directory_vanished`.
The remover is unidentified (no log of that second). relais picks the crate up
with its next dependency bump.

## Verification

`cargo test -p greenharness-slots`.
