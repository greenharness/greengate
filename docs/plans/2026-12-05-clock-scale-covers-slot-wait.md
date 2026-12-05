---
status: done
branch: prog/follow-ups/f48-clock-scale-covers-slot-wait
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f48-clock-scale-covers-slot-wait
plan-id: p-01M92S5M31W3Y5RCDXW4P4764V
---
# f48: the test clock scale covers slotWait

## Review panel

👉 **Decide:** none — approve if scaling `slotWait` at its parse, with the unit test and the sibling test following, is the whole change.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** the `the_busy_policy_is_env_then_file_then_wait` unit test joins Phase 1; Verification gains baselines and a shipped-build check.
**Verdicts:** round 1 four approve-with-changes; round 2 three approve, backend approve-with-changes; 5 carried (exact commands, scale bounds); words 212 → 257 (×1.21); remove 0, merge 0.

## Picture

```
before                         after
slotWait 3 -> 3 s              slotWait 3 -> scaled(3 s) = 0.75 s
test sleep 5 (real)            test sleep secs(5.0) = 1.25 s
~6 s per run                   same 5:3 ratio, a quarter of the time
shipped binary: unchanged      shipped binary: scaled() is the identity
```

The wait and the test's sleep now shrink together, so the ratio holds.

## Goal
`greengate.slotWait` follows `GREENGATE_TEST_CLOCK_SCALE` in a `test-hooks` build, so `a_commit_never_defers_behind_its_own_checks` shrinks its `sleep` and `slotWait` together, keeping their ratio.

## Non-goals
- No change to `warnSlotWait`, `greengate.timeout` or `greengate.idleTimeout`.
- No change to a shipped binary: `clock::scaled` is the identity there.

## Code review
- greengate: backend, lang:rust (tui left out: no output; unix left out: scaling is platform-neutral and test-only)

## Behaviour
- `crates/greengate-runtime/src/host_slots.rs` builds `BusyPolicy::Defer { slot_wait }` with `crate::clock::scaled(Duration::from_secs(secs))`.
- `crates/greengate/tests/it/busy_defers.rs`: the sibling test's `sleep 5` becomes `secs(5.0)`; the one-wait test compares `waited_ms` with the scaled `slotWait` (less 10%).

## Phases
- [x] Phase 1 — `crates/greengate-runtime/src/host_slots.rs` scales the parse and its unit test `the_busy_policy_is_env_then_file_then_wait` expects `clock::scaled(from_secs(n))`; `crates/greengate/tests/it/busy_defers.rs` follows; ticket Resolution written.

## Verification
- `cargo test -p greengate --test it busy_defers`: all pass (84.9 s for the file at the first cut). `a_commit_never_defers_behind_its_own_checks` alone, six runs after the review fix (`slotWait 6`, `secs(10.0)`, scale 0.25): 6.3–6.6 s wall each, all pass; its two sequential 2.5 s sleeps against a 1.5 s `slotWait`. Before: two 5 s sleeps, so at least 10 s (not re-measured).
- Tests with `slotWait 1` (run_stamp, test_selected, snapshot_deps) pass in the commit gate.
- `cargo test -p greengate-runtime host_slots`: passes with and without `--features test-hooks`.
- A build without `test-hooks` parses `slotWait 3` as 3 s: `scaled` is the identity (`clock.rs`).


## Decision log
- 2026-12-05: implementation review found `slotWait 3` scaled to 0.75 s, below the 1 s that flaked under load; the sibling test now uses `slotWait 6` and `secs(10.0)`, a 1.5 s allowance, trading half the saving for the margin. The body edited after the panel (Behaviour, Verification) records this.

## Implementation review
- implementation-review: round 1 rework (wall times, 0.75 s allowance); delta approve-with-changes; ticket text and the scale-1.0 assertion fixed.
- backend: round 1 and delta approve-with-changes; the 1.5 s allowance fixed; one literal `slotWait 6` kept as deliberate.
- lang:rust: round 1 approve-with-changes, delta approve; float cast kept as deliberate.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=57bb44220995 -->
