# Full reviews: A detached slot run ends on a stalled line

Plan: [2026-12-19-detached-slot-run-ends-on-stall.md](2026-12-19-detached-slot-run-ends-on-stall.md). All seats ran on sonnet.

## Round 1 (body 1d38b754ab0f)

- **backend**, approve-with-changes (18k, 23 s):
  1. high: the Goal did not state the trade-off (a worker behind one long holder now ends at 300 s). Accepted in modified form: the cost is stated, and a post-release count is a follow-up. The "proceed only if" gate was not adopted, because the journal cannot show a quiet spell before a past admission.
  2. medium: the Verification cases were not named. Accepted.
  3. low: no production measure. Rejected: it belongs in a follow-up ticket.
  4. low: no reasons for omitted profiles. Rejected: none was omitted.
- **lang:rust**, approve-with-changes (24k, 36 s):
  1. medium: the unit tests do not guard `run`'s wiring. Accepted: the integration test plus a revert check.
  2. medium: where the warning prints. Accepted.
  3. low: a short `--wait` case. Accepted.
  4. low: stale 1800 sites. Accepted.
  5. low: a wall-clock timing assumption. Accepted.
- **tui**, approve-with-changes (18k, 22 s):
  1. medium: the `rerun:` line should repeat `--detach`. Rejected: ADR-0028 decides it is a foreground command.
  2. medium: the worker's ceiling message. Accepted.
  3. low: help text and every 1800 site. Accepted.
  4. low: the rerun test at line 1944. Accepted.
- **unix**, approve-with-changes (17k, 20 s):
  1. medium: exit 75 for both ends. Accepted.
  2. medium: the precedence of the seam. Accepted.
  3. low: a `--wait 200` case. Accepted.
  4. low: no `--wait 3600` in the rerun line. Accepted.

## Round 2 (body 85bc26290e8c)

- **backend**, approve-with-changes (21k, 9 s). Carried into implementation:
  - the test checks that the holder's slot is still held;
  - the "detached" ceiling wording applies only when the ceiling is `DETACHED_MAX_WAIT`;
  - the pilot checks that the holder is still held.
- **lang:rust**, approve-with-changes (29k, 12 s). Carried: the ceiling message keeps `--wait {n}s` and appends ` (detached default)` only at `DETACHED_MAX_WAIT`, so `slot_run.rs:1397` stays valid.
- **tui**, approve (21k, 5 s). Carried: assert that the warning appears exactly once. Optional: a docs note that a stalled worker can be rerun with `--detach`.
- **unix**, approve (20k, 6 s). Carried: assert the holder's slot file; review the 1800 matches in the test files too.

## Codex (gpt, high effort)

approve-with-changes. Carried into implementation:
1. medium: the ceiling wording and a test of the warning count. Use an invalid seam in the detached timeout test.
2. medium: "grep 1800 clean" is too broad. Keep relais's 1800 s default, the historical evidence and the regression thresholds.
3. medium: update the stall statements in `docs/host-slots.md` (around lines 333-343) and `slot_cmd.rs:11`. Scope "no stall window" to foreground callers.
