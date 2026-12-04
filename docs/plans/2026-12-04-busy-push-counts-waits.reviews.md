# f09 plan reviews (reference)

Panel on `docs/plans/2026-12-04-busy-push-counts-waits.md`, body sha dd902486f4ce after round 2.

## Round 1
- backend (sonnet): approve-with-changes. High: no Verification section (added). Medium: no bound stated for the two short rows (added). Low: confirm waited_ms is monotonic (checked: `started.elapsed()` in host_slots.rs).
- lang:rust (sonnet): approve-with-changes. Medium: "under a millisecond" wording (replaced). Low: no verification step (added). Low: unwrap_or(0) hides a type change (replaced with expect).
- tui (sonnet): approve-with-changes. Medium: sub-millisecond wording was a wall-clock bound (replaced). Medium: failure message lacks waited_ms values (added). Low: name the waits() helper.
- unix (sonnet): approve. Low: sub-millisecond wording (replaced).

## Round 2
- backend (sonnet): approve-with-changes. Low: assert every row outcome is deferred; low: give the expected failure text. Carried into implementation.
- lang:rust (sonnet): approve. Two lows (the monotonic cite; pin the mutation line). Carried into implementation.
- tui (sonnet): approve. Two lows (name the waits() helper; "waited ~0" in the picture). Carried into implementation.
- unix (sonnet): approve. Low: say a run with two or more short rows at or above 3000 is a failure. Carried into implementation.

Round-2 edits to the body were reverted: after round 2 only high or blocking findings may change the body, so these are carried into implementation.
