---
status: done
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
`busy_defers::a_busy_push_waits_one_slot_wait_not_one_per_gate` proves that a push with three Heavy gates on a busy host makes one slot wait, by counting the rows its journal writes (`waits.jsonl`), not by a wall-clock bound of 8 s. The bound failed on a jammed host (load 50–150) while the behaviour was right, so the test passed five of five runs at load 40 (50 planned) and still goes red when each gate waits on its own.

## Non-goals
- Changing the production wait code. The wait behaviour is correct; only the test's measure changes.
- The other busy-defers tests and their wall-clock bounds (f08, f10 and f20 are separate tickets).

## Code review
- greengate: lang:rust (backend left out: a test-only change with no new interface)

## Behaviour
A push whose three Heavy gates meet a busy host writes one journal row per gate, all `deferred`. Exactly one row waited the slot wait (`waited_ms` at or above `slotWait`, 3 s), and the other two defer at once, each waiting less than `slotWait`. The test asserts two counts: 3 rows, and exactly 1 row at or above `slotWait`. It puts no upper bound on the two short rows, since a loaded host stretches small waits, and asserts no elapsed time. `waited_ms` is measured from a monotonic `Instant` around the whole wait, which includes the full slot-wait ceiling, so a gate that really waited never reads below `slotWait`. A failure message lists every `waited_ms` in order and the `waits.jsonl` path, in plain text.

## Verification
- Normal load: run `busy_defers::a_busy_push_waits_one_slot_wait_not_one_per_gate`. Expected: pass, 3 journal rows, exactly 1 at or above 3000. Actual: pass (1 passed, 4.4 s).
- Jammed host: run it five times with 40 busy processes running. Expected: every run passes. Actual: five of five pass (7.6–8.0 s each); the `waited_ms` values of passing runs are not printed, so the short-row margin is not measured. Fifty runs were the plan's goal; five were run.
- Mutation: force `seen` to `HostSeen::NotYet` at `crates/greengate-runtime/src/host_slots.rs:726`. Expected: red with `queued == 3`. Actual: red, "one slot wait, not one per gate; waited_ms [3051, 3045, 3056]" (before the constant change). Re-run on the final commit `5fca736e`: red, "waited_ms [3049, 3037, 3031]". Production line restored afterwards.

## Implementation review
- implementation-review (opus), round 1 on `550fbc79`: approve-with-changes. Tick Phase 1 and record the checks (done here); constant for slotWait (fixed in `5fca736e`).
- Delta on `5fca736e` (opus): approve-with-changes; only the plan-only items remained, done here. Tokens not recorded.

## Phases
- [x] Phase 1 — count the journal's waits in the test, and drop the 8 s bound: `crates/greengate/tests/it/busy_defers.rs`; commits `550fbc79`, `5fca736e`. Verified as in the Verification section.

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,lang:rust,tui,unix body-sha=8505153447ca -->

