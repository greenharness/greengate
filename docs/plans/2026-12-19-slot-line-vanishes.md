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
ticket at the back when `queue/` is gone or removed and made again by another process (it is not the directory its open handle holds) (`join_queue` factored out of
`Waiter::new_in_on`). Test: `a_waiter_rejoins_a_line_whose_directory_vanished`.
The remover is unidentified (no log of that second). relais picks the crate up
with its next dependency bump.

## Verification

`cargo test -p greenharness-slots` (all pass, 2026-12-19): `a_waiter_rejoins_a_line_whose_directory_vanished` (one waiter, directory removed, next poll is granted in a fresh line) and `two_waiters_both_rejoin_a_line_made_again` (two waiters, directory removed; the first poll makes it again and is granted, the second finds its `queue/` handle stale, rejoins and waits instead of erroring).

A waiter holds `queue/` open from its join and rejoins when `queue/` is missing or is not the directory it holds (an open handle keeps its inode, so a reused inode number cannot fool it); a single ticket removed from a standing line still errs `NotFound`. Slots held in the removed directory keep flocks on unlinked files, so the cap may be exceeded until they finish; accepted.
