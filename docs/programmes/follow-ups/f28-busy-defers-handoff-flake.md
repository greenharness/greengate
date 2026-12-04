+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# The busy-defers slot handoff test is timing-sensitive

## Question

`tests/it/busy_defers.rs`,
`a_rehearsal_hands_its_slot_to_the_next_heavy_gate`, failed once in the
6.1.2 land rehearsal at host load about 128 (suite 3491 s). It passes alone
in 5 s. Its slot handoff depends on timing. Should it wait on an event
instead of a clock, or should its bound be pinned like the other gate
timeouts?

## Look at

- `tests/it/busy_defers.rs`, the handoff test and its timing.

## Evidence

- Inbox line, 2026-11-29, commit `50c61cdc`.
- 2026-12-04: a second test in the same file,
  `busy_defers::a_commit_never_defers_behind_its_own_checks`, failed once on
  the ubuntu `hooks` job of greengate#622 (a land outcome-type tidy that does
  not touch it) and passed on rerun. Look at both tests' timing: the same fix
  likely covers them.
- f08 and f09 are the same class of flake (load-dependent waits in the
  host-slot tests).

## Answer looks like

- The test passes at load 40 and 120 without a widened shipped bound.
- The fix is a wait on the handoff, or a pinned test override, recorded in
  the ticket's closing commit.
