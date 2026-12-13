+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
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

## Resolution

Two test changes in `crates/greengate/tests/it/busy_defers.rs`; no shipped bound moved.

- `a_rehearsal_hands_its_slot_to_the_next_heavy_gate` waits on events, not a clock: the `took < 9 s` bound is gone, and the handoff is proved by the journal's one `handed` row for gate `two` under gate `one`'s pid and by the outside waiter's grant coming no earlier than the second gate's run. Negative control: with the hook call's `&REHEARSAL` set to `&[]`, it fails on the grant-order assertion ("no handoff"), with 3 `admitted` rows and 0 `handed` in the journal.
- `a_commit_never_defers_behind_its_own_checks` gets a pinned test override, a mitigation: `slotWait` 1 → 3 s and `slow.sh` `sleep 2` → `sleep 5` (real seconds; the sibling extension stays covered; the test takes about 6 s longer). Its CI failure log (#622, attempt 1) could not be fetched, so the cause is unconfirmed. The likely cause is a first check not yet granted when the second's `slotWait` ran out. Still to tell apart: delayed first grant, release-time interleaving, and admission-lock contention. Counting a queued sibling as the commit's own work would be an ADR-0022 policy change. Filed to the repository inbox (`$(git rev-parse --git-common-dir)/greenharness/inbox.md`, 2026-12-04) for the next filing.
- A busy-loop harness on macOS reproduced neither failure before the fix (load 40–280). After it, both tests passed 24/24 at load about 40 and 24/24 at load 120–230: a no-regression check, not proof.

Plan: `docs/plans/2026-12-04-f28-busy-defers-handoff-flake.md`.

gist: handoff test proved by journal events, not a 9 s clock; sibling test margin widened, cause filed.
