---
status: active
branch: prog/follow-ups/f09-busy-push-wall-clock-bound
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f09-busy-push-wall-clock-bound
plan-id: p-01M905ZK7JDKQZCJD07QDZA444
---
# f09: a busy push counts its waits, not seconds

## Review panel

👉 **Decide:** none — approve if counting the journal's waits, not seconds, still makes the one-wait test go red under the mutation.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all sonnet).
**Changed by review:** the test now asserts three deferred rows and exactly one at or above the slot wait, and lists the waits on failure; the Verification section was added in round 1.
**Verdicts:** round 1: backend, lang:rust and tui approve-with-changes, unix approve; round 2: backend approve-with-changes, lang:rust, tui and unix approve. 9 low or medium nits carried into implementation: the outcome check, the failure text and the helper name. Words 299 → 435 for the Verification and waits claims, which the review found blocking or unverifiable; then 458 with the round-2 wording. Full reviews: `docs/plans/2026-12-04-busy-push-counts-waits.reviews.md`.

## Picture

```
three Heavy gates, busy host           journal rows written
  gate one  waits slotWait 3 s  ----->  one: waited 3 s   (the one wait)
  gate two  defers at once      ----->  two: waited ~0
  gate three defers at once     ----->  three: waited ~0
test asserts: 3 rows, exactly 1 with waited >= 3 s, no elapsed time
```

The picture shows that the three gates write three rows but only the first one queues for the slot wait; the test counts that instead of timing the push.

## Goal
`busy_defers::a_busy_push_waits_one_slot_wait_not_one_per_gate` proves that a push with three Heavy gates on a busy host makes one slot wait, by counting the rows its journal writes (`waits.jsonl`), not by a wall-clock bound of 8 s. The bound failed on a jammed host (load 50–150) while the behaviour was right, so the test passes at load 40 or more and still goes red when each gate waits on its own.

## Non-goals
- Changing the production wait code. The wait behaviour is correct; only the test's measure changes.
- The other busy-defers tests and their wall-clock bounds (f08, f10 and f20 are separate tickets).

## Code review
- greengate: lang:rust (backend left out: a test-only change with no new interface)

## Behaviour
A push whose three Heavy gates meet a busy host writes one journal row per gate, all `deferred`. Exactly one row waited the slot wait (`waited_ms` at or above `slotWait`, 3 s), and the other two defer at once, each waiting less than `slotWait`. The test asserts two counts: 3 rows, and exactly 1 row at or above `slotWait`. It puts no upper bound on the two short rows, since a loaded host stretches small waits, and asserts no elapsed time. `waited_ms` is measured from a monotonic `Instant` around the whole wait, which includes the full slot-wait ceiling, so a gate that really waited never reads below `slotWait`. A failure message lists every `waited_ms` in order and the `waits.jsonl` path, in plain text.

## Verification
- Normal load: run `busy_defers::a_busy_push_waits_one_slot_wait_not_one_per_gate`; expect pass, 3 journal rows, exactly 1 with `waited_ms` at or above 3000.
- Jammed host: about 50 runs with synthetic load (40 or more busy processes); expect every run to pass.
- Mutation: disable the `BUSY_SEEN` short-circuit in `crates/greengate-runtime/src/host_slots.rs`; expect red with 3 rows at or above 3000 (`queued == 3`); restore the code afterwards.

## Phases
- [ ] Phase 1 — count the journal's waits in the test, and drop the 8 s bound: `crates/greengate/tests/it/busy_defers.rs`; becomes one commit. Verify as in the Verification section.

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,lang:rust,tui,unix body-sha=dd902486f4ce -->

