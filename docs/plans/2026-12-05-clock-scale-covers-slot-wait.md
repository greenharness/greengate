---
status: active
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
- [ ] Phase 1 — `crates/greengate-runtime/src/host_slots.rs` scales the parse and its unit test `the_busy_policy_is_env_then_file_then_wait` expects `clock::scaled(from_secs(n))`; `crates/greengate/tests/it/busy_defers.rs` follows; ticket Resolution written.

## Verification
- `cargo test -p greengate --test it busy_defers`: all pass; wall time of `a_commit_never_defers_behind_its_own_checks` was about 6 s before and about 1.5 s after, same machine.
- Tests with `slotWait 1` (run_stamp, test_selected, snapshot_deps) pass in the commit gate.
- `cargo test -p greengate-runtime host_slots`: passes with and without `--features test-hooks`.
- A build without `test-hooks` parses `slotWait 3` as 3 s: `scaled` is the identity (`clock.rs`).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=57bb44220995 -->
